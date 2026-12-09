// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Standard algorithms whose bodies were rewritten to do less work, each held
//! to the body before it on random inputs: the earlier body is written here as
//! it was, and every answer, a failure among them, is the same. The generated
//! units are the fixtures `build.rs` writes from `tests/forge/conformance/
//! fixtures.json`, mounted as siblings, as the numerical harness mounts them.
//!
//! - `acl_granted_answers_as_its_climbing_body`: `sce:std/acl/acl_granted`
//!   decides each privilege from its own grants and its parent's verdict, where
//!   the earlier body walked up from each privilege and judged every entry of
//!   `acl` again at each step.
//! - `acl_membership_answers_as_its_rescanning_body`: `sce:std/acl/acl_membership`
//!   walks the groups it has found as its queue, as the earlier body did: a
//!   queue of every membership saved no work and outgrew the 256 groups the
//!   answer holds, failing a walk of more memberships than that, so it was
//!   taken back, and the walk is held here to the earlier body past it.
//! - `changes_apply_answers_as_its_selecting_body`: `sce:std/sync/changes_apply`
//!   takes the items the log names in ascending order, each by its last row,
//!   and the items of `state` between them, where the earlier body chose each
//!   item of the answer anew from every row and item, each judged by a walk of
//!   the whole log.
//! - `merkle_prune_answers_as_its_counting_body` and
//!   `merkle_prune_prunes_a_digest_longer_than_its_answer`:
//!   `sce:std/merge/merkle_prune` reads the siblings after a node from where it
//!   stands and an ancestor's place by a binary search of the digest itself,
//!   holding no list the digest's length sizes, where the earlier body counted
//!   the siblings at each step of the walk over the whole digest.
//! - `undo_field_plan_answers_as_its_rescanning_body`:
//!   `sce:std/merge/undo_field_plan` reads the batch's writes once and plans a
//!   step from each, where the earlier body walked every version to find them,
//!   and every version again to find the earlier writes of each.
//!
//! Gated on `alloc`, as the numerical harness is.
#![cfg(feature = "alloc")]

use std::cmp::Ordering;
use std::collections::BTreeSet;

use sce_portable_bytes::{Inline, ListStorage};

#[allow(clippy::all, unused_imports, unused_variables, dead_code)]
mod generated {
    pub mod acl_ace {
        include!(concat!(env!("OUT_DIR"), "/acl_ace.rs"));
    }
    pub mod acl_edge {
        include!(concat!(env!("OUT_DIR"), "/acl_edge.rs"));
    }
    pub mod acl_granted {
        include!(concat!(env!("OUT_DIR"), "/acl_granted.rs"));
    }
    pub mod acl_membership {
        include!(concat!(env!("OUT_DIR"), "/acl_membership.rs"));
    }
    pub mod field_version {
        include!(concat!(env!("OUT_DIR"), "/field_version.rs"));
    }
    pub mod field_version_compare {
        include!(concat!(env!("OUT_DIR"), "/field_version_compare.rs"));
    }
    pub mod hlc_compare {
        include!(concat!(env!("OUT_DIR"), "/hlc_compare.rs"));
    }
    pub mod hlc_timestamp {
        include!(concat!(env!("OUT_DIR"), "/hlc_timestamp.rs"));
    }
    pub mod acl_privilege {
        include!(concat!(env!("OUT_DIR"), "/acl_privilege.rs"));
    }
    pub mod change_entry {
        include!(concat!(env!("OUT_DIR"), "/change_entry.rs"));
    }
    pub mod changes_apply {
        include!(concat!(env!("OUT_DIR"), "/changes_apply.rs"));
    }
    pub mod item_version {
        include!(concat!(env!("OUT_DIR"), "/item_version.rs"));
    }
    pub mod merkle_node {
        include!(concat!(env!("OUT_DIR"), "/merkle_node.rs"));
    }
    pub mod merkle_prune {
        include!(concat!(env!("OUT_DIR"), "/merkle_prune.rs"));
    }
    pub mod undo_field_plan {
        include!(concat!(env!("OUT_DIR"), "/undo_field_plan.rs"));
    }
    pub mod undo_step {
        include!(concat!(env!("OUT_DIR"), "/undo_step.rs"));
    }
}

use generated::acl_ace::AclAcePayload;
use generated::acl_edge::AclEdgePayload;
use generated::acl_privilege::AclPrivilegePayload;
use generated::change_entry::ChangeEntryPayload;
use generated::field_version::FieldVersionPayload;
use generated::item_version::ItemVersionPayload;
use generated::merkle_node::MerkleNodePayload;
use generated::undo_step::UndoStepPayload;

/// What a call answers: the list it returns, or the name of its failure in the
/// contract (`precondition`, `capacity-exceeded`).
type Answer<T> = Result<Vec<T>, &'static str>;

const PRECONDITION: &str = "precondition";
const CAPACITY_EXCEEDED: &str = "capacity-exceeded";

/// A small deterministic generator, the one `causal::tests` draws with.
struct Rng(u64);

impl Rng {
    fn step(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.step() % n as u64) as usize
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.step() % 100 < percent
    }
}

// sce:std/acl/acl_granted

/// The principals of RFC 3744 an entry may name in place of a user or a group.
const DAV_ALL: u32 = 4_294_967_295;
const DAV_AUTHENTICATED: u32 = 4_294_967_294;
const DAV_UNAUTHENTICATED: u32 = 4_294_967_293;
const DAV_OWNER: u32 = 4_294_967_292;

/// The most privileges the tree `sce:std/acl/acl_granted` takes holds, and so
/// the most its answer holds: a server's vocabulary of privileges.
const PRIVILEGES: usize = 32;

/// The privileges `sce:std/acl/acl_granted` grants over `tree` (each an id and
/// its parent) and `acl` (each a principal and a privilege).
fn granted(
    tree: &[(u32, u32)],
    acl: &[(u32, u32)],
    user: u32,
    groups: &[u32],
    owner: u32,
) -> Answer<u32> {
    let tree: Vec<AclPrivilegePayload> = tree
        .iter()
        .map(|&(id, parent)| AclPrivilegePayload { id, parent })
        .collect();
    let acl: Vec<AclAcePayload> = acl
        .iter()
        .map(|&(principal, privilege)| AclAcePayload {
            principal,
            privilege,
        })
        .collect();
    let groups: Vec<u32> = groups.to_vec();
    let mut out = <Inline as ListStorage>::empty_list();
    generated::acl_granted::acl_granted(&tree, &acl, user, &groups, owner, &mut out)
        .map_err(|failure| failure.contract_name())?;
    Ok(out.as_slice().to_vec())
}

/// Whether an entry of `principal` applies to `user`, a member of `groups`,
/// on a resource `owner` owns.
fn applies(principal: u32, user: u32, groups: &[u32], owner: u32) -> bool {
    let named = principal == DAV_ALL
        || (principal == DAV_AUTHENTICATED && user != 0)
        || (principal == DAV_UNAUTHENTICATED && user == 0);
    let who = if principal == DAV_OWNER {
        owner
    } else {
        principal
    };
    named || (who != 0 && user != 0 && who < DAV_OWNER && (who == user || groups.contains(&who)))
}

/// The privileges granted as the body before each privilege was decided from
/// its parent's verdict computed them, written here as it was: the tree's shape
/// held entry by entry, then from each privilege a walk up its parents, at
/// most as many steps as privileges stand before it, every entry of `acl`
/// judged again at each step, each parent found by the last entry that names
/// it.
fn granted_by_the_earlier_body(
    tree: &[(u32, u32)],
    acl: &[(u32, u32)],
    user: u32,
    groups: &[u32],
    owner: u32,
) -> Answer<u32> {
    let mut out = Vec::new();
    for (n, &(id, parent)) in tree.iter().enumerate() {
        let shaped = if n == 0 {
            id == 0 && parent == 0
        } else {
            id != 0
        };
        if !shaped {
            return Err(PRECONDITION);
        }
        let mut parent_earlier = n == 0;
        for &(earlier, _) in &tree[..n] {
            if earlier == parent {
                parent_earlier = true;
            }
            if earlier == id {
                return Err(PRECONDITION);
            }
        }
        if !parent_earlier {
            return Err(PRECONDITION);
        }
        let (mut at, mut up) = (id, parent);
        let mut is_granted = false;
        let mut steps = 0;
        loop {
            is_granted |= acl.iter().any(|&(principal, privilege)| {
                privilege == at && applies(principal, user, groups, owner)
            });
            if is_granted || at == 0 || steps >= n {
                break;
            }
            at = up;
            if let Some(&(_, above)) = tree.iter().rev().find(|&&(entry, _)| entry == at) {
                up = above;
            }
            steps += 1;
        }
        if is_granted {
            if out.len() == PRIVILEGES {
                return Err(CAPACITY_EXCEEDED);
            }
            out.push(id);
        }
    }
    Ok(out)
}

/// A tree of `size` privileges, DAV:all first, each other one under a
/// privilege before it; when `broken`, its ids may repeat, one entry may be
/// replaced by any other, and the whole may be reversed.
fn tree_of(rng: &mut Rng, size: usize, broken: bool) -> Vec<(u32, u32)> {
    let mut tree = vec![(0, 0)];
    for _ in 1..size {
        let mut id = 1 + rng.below(size * 2) as u32;
        while !broken && tree.iter().any(|&(held, _)| held == id) {
            id += 1;
        }
        let parent = tree[rng.below(tree.len())].0;
        tree.push((id, parent));
    }
    if broken && rng.chance(50) {
        let at = rng.below(tree.len());
        tree[at] = (rng.below(5) as u32, rng.below(size * 2) as u32);
    }
    if broken && rng.chance(20) {
        tree.reverse();
    }
    tree
}

/// An ACL of up to `entries` entries over `tree`: each names DAV:all,
/// DAV:authenticated, DAV:unauthenticated, DAV:owner, no one or one of
/// `principals` principals, and grants a privilege of the tree, or now and
/// then one it does not hold.
fn acl_of(rng: &mut Rng, tree: &[(u32, u32)], entries: usize, principals: u32) -> Vec<(u32, u32)> {
    let named = [
        DAV_ALL,
        DAV_AUTHENTICATED,
        DAV_UNAUTHENTICATED,
        DAV_OWNER,
        0,
    ];
    (0..rng.below(entries + 1))
        .map(|_| {
            let pick = rng.below(named.len() + principals as usize);
            let principal = if pick < named.len() {
                named[pick]
            } else {
                1 + (pick - named.len()) as u32
            };
            let privilege = if rng.chance(80) {
                tree[rng.below(tree.len())].0
            } else {
                rng.below(64) as u32
            };
            (principal, privilege)
        })
        .collect()
}

/// `sce:std/acl/acl_granted` against the body before it on small random
/// trees: well formed or broken, an ACL that names the special principals, the
/// user, its groups and others, a user and an owner that may be no one. Red if
/// a privilege is no longer granted through a parent (`out` not read for the
/// parent), if an entry that does not apply grants, if an aggregate grants its
/// parent, or if the tree's shape is no longer held entry by entry.
#[test]
fn acl_granted_answers_as_its_climbing_body() {
    let mut rng = Rng(0x5EED_0AC1_0001);
    let (mut held, mut refused) = (0, 0);
    for round in 0..20_000 {
        let size = 1 + rng.below(12);
        let broken = rng.chance(15);
        let tree = tree_of(&mut rng, size, broken);
        let principals = 6;
        let user = if rng.chance(20) {
            0
        } else {
            1 + rng.below(principals) as u32
        };
        let groups: Vec<u32> = (0..rng.below(4))
            .map(|_| 1 + rng.below(principals + 3) as u32)
            .collect();
        let owner = if rng.chance(30) {
            0
        } else {
            1 + rng.below(principals) as u32
        };
        let acl = acl_of(&mut rng, &tree, 8, principals as u32 + 3);
        let earlier = granted_by_the_earlier_body(&tree, &acl, user, &groups, owner);
        held += usize::from(earlier.as_ref().is_ok_and(|out| !out.is_empty()));
        refused += usize::from(earlier.is_err());
        assert_eq!(
            granted(&tree, &acl, user, &groups, owner),
            earlier,
            "round {round}: tree {tree:?}, acl {acl:?}, user {user}, groups {groups:?}, owner {owner}"
        );
    }
    assert!(
        held > 4_000,
        "a privilege is granted often enough to be judged: {held}"
    );
    assert!(
        refused > 400,
        "a tree is refused often enough to be judged: {refused}"
    );
}

/// `sce:std/acl/acl_granted` against the body before it on trees of
/// [`PRIVILEGES`] privileges, the most its tree and its answer hold, a path
/// among them, ACLs of up to 256 entries, and ACLs of 300 entries that all
/// apply. Red as the small trees are, if a privilege deep in a path stops being
/// granted through its root, and if the body holds the entries that apply in a
/// list of its own, which 300 of them overflow where the earlier body answered.
#[test]
fn acl_granted_answers_as_its_climbing_body_at_its_bounds() {
    let mut rng = Rng(0x5EED_0AC1_0002);
    for round in 0..8 {
        let tree: Vec<(u32, u32)> = if round % 2 == 0 {
            tree_of(&mut rng, PRIVILEGES, false)
        } else {
            (0..PRIVILEGES as u32)
                .map(|id| (id, id.saturating_sub(1)))
                .collect()
        };
        let acl = acl_of(&mut rng, &tree, 256, 40);
        let groups: Vec<u32> = (0..rng.below(64))
            .map(|_| 1 + rng.below(40) as u32)
            .collect();
        let user = 1 + rng.below(40) as u32;
        let owner = rng.below(40) as u32;
        assert_eq!(
            granted(&tree, &acl, user, &groups, owner),
            granted_by_the_earlier_body(&tree, &acl, user, &groups, owner),
            "round {round}"
        );
        let every: Vec<(u32, u32)> = (0..300)
            .map(|at| (DAV_ALL, tree[at % tree.len()].0))
            .collect();
        let earlier = granted_by_the_earlier_body(&tree, &every, user, &groups, owner);
        assert!(
            earlier.is_ok(),
            "round {round}: 300 entries that apply answer"
        );
        assert_eq!(
            granted(&tree, &every, user, &groups, owner),
            earlier,
            "round {round}: 300 entries that apply"
        );
    }
}

// sce:std/acl/acl_membership

/// The groups `sce:std/acl/acl_membership` lists for `user` over `edges`, each
/// a member and its group.
fn membership(edges: &[(u32, u32)], user: u32) -> Answer<u32> {
    let edges: Vec<AclEdgePayload> = edges
        .iter()
        .map(|&(member, group)| AclEdgePayload { member, group })
        .collect();
    let mut found = <Inline as ListStorage>::empty_list();
    generated::acl_membership::acl_membership(&edges, user, &mut found)
        .map_err(|failure| failure.contract_name())?;
    Ok(found.as_slice().to_vec())
}

/// The groups listed as the body before the walk queued its memberships listed
/// them, written here as it was: a breadth-first walk whose queue is what it
/// has found, each membership of the principal it looks up checked against
/// every group found so far.
fn membership_by_the_earlier_body(edges: &[(u32, u32)], user: u32) -> Answer<u32> {
    let mut found: Vec<u32> = Vec::new();
    let mut next = 0;
    let mut current = user;
    let mut more = user != 0;
    while more {
        for &(member, group) in edges {
            if member == current && group != user && group != 0 && !found.contains(&group) {
                if found.len() == 256 {
                    return Err(CAPACITY_EXCEEDED);
                }
                found.push(group);
            }
        }
        more = next < found.len();
        if more {
            current = found[next];
            next += 1;
        }
    }
    Ok(found)
}

/// `sce:std/acl/acl_membership` against the body before it on random graphs:
/// a few principals or many, cycles, memberships of no one and in no group,
/// a membership given twice, asked of every principal and of no one; and on a
/// chain of 256 groups and one of 300, a full graph of 16 principals, and a full
/// graph of 20, whose 400 memberships lead to 19 groups. Red if a group found
/// again is looked up again (a group is listed twice), if a group is listed
/// where it is looked up rather than where it is first met (the order moves),
/// if the user is listed among its own groups, or if the walk holds its
/// memberships in a list of its own, which the graph of 20 overflows where the
/// earlier body answered.
#[test]
fn acl_membership_answers_as_its_rescanning_body() {
    let mut rng = Rng(0x5EED_0AC1_0003);
    let mut held = 0;
    for round in 0..30_000 {
        let principals = 2 + rng.below(12);
        let edges: Vec<(u32, u32)> = (0..rng.below(30))
            .map(|_| (rng.below(principals) as u32, rng.below(principals) as u32))
            .collect();
        let user = rng.below(principals + 1) as u32;
        let earlier = membership_by_the_earlier_body(&edges, user);
        held += usize::from(earlier.as_ref().is_ok_and(|found| found.len() > 1));
        assert_eq!(
            membership(&edges, user),
            earlier,
            "round {round}: edges {edges:?}, user {user}"
        );
    }
    assert!(
        held > 5_000,
        "a walk meets more than one group often enough to be judged: {held}"
    );
    for length in [256, 300] {
        let chain: Vec<(u32, u32)> = (1..=length).map(|member| (member, member + 1)).collect();
        for user in [1, 2, 128, 256, 257] {
            assert_eq!(
                membership(&chain, user),
                membership_by_the_earlier_body(&chain, user),
                "the chain of {length}, from {user}"
            );
        }
    }
    let full: Vec<(u32, u32)> = (0..256).map(|at| (1 + at / 16, 1 + at % 16)).collect();
    for user in [1, 9, 16] {
        assert_eq!(
            membership(&full, user),
            membership_by_the_earlier_body(&full, user),
            "the full graph, from {user}"
        );
    }
    let dense: Vec<(u32, u32)> = (0..400).map(|at| (1 + at / 20, 1 + at % 20)).collect();
    for user in [1, 20] {
        let earlier = membership_by_the_earlier_body(&dense, user);
        assert!(earlier.is_ok(), "19 groups answer, from {user}");
        assert_eq!(
            membership(&dense, user),
            earlier,
            "the full graph of 20, from {user}"
        );
    }
}

// sce:std/sync/changes_apply

/// An item of a replica's state and the token it was written at.
type Held = (u64, u64);

/// A row of a change log: its item, its `op` (1 add, 2 modify, 3 delete) and
/// its token.
type Change = (u64, u8, u64);

/// The items `sce:std/sync/changes_apply` leaves after it applies `log` to
/// `state`.
fn applied(state: &[Held], log: &[Change]) -> Answer<Held> {
    let state: Vec<ItemVersionPayload> = state
        .iter()
        .map(|&(item, token)| ItemVersionPayload { item, token })
        .collect();
    let log: Vec<ChangeEntryPayload> = log
        .iter()
        .map(|&(item, op, token)| ChangeEntryPayload { item, op, token })
        .collect();
    let mut out = <Inline as ListStorage>::empty_list();
    generated::changes_apply::changes_apply(&state, &log, &mut out)
        .map_err(|failure| failure.contract_name())?;
    Ok(out
        .as_slice()
        .iter()
        .map(|held: &ItemVersionPayload| (held.item, held.token))
        .collect())
}

/// What `state` holds of `item` once `log` is applied, as the earlier body
/// judged it by a walk of the whole log: whether it is present, and its token.
fn decided(item: u64, held: Option<u64>, log: &[Change]) -> (bool, u64) {
    match log.iter().rev().find(|&&(named, _, _)| named == item) {
        Some(&(_, op, token)) => (op != 3, token),
        None => (held.is_some(), held.unwrap_or(0)),
    }
}

/// The items left as the body before each round took the next item the log
/// names applied them, written here as it was: the inputs held to their order
/// first, then each item of the answer chosen anew as the least present item
/// above the last one, among every item of `state` and every row of `log`,
/// each judged by a walk of the whole log.
fn applied_by_the_earlier_body(state: &[Held], log: &[Change]) -> Answer<Held> {
    let ascending = state.windows(2).all(|pair| pair[1].0 > pair[0].0);
    let ordered = log.windows(2).all(|pair| pair[1].2 >= pair[0].2);
    if !ascending || !ordered || log.iter().any(|&(_, op, _)| !(1..=3).contains(&op)) {
        return Err(PRECONDITION);
    }
    let mut out = Vec::new();
    let mut last: Option<u64> = None;
    loop {
        let above = |item: u64| last.is_none_or(|taken| item > taken);
        let mut best: Option<Held> = None;
        for &(item, token) in state {
            if above(item) && best.is_none_or(|(least, _)| item < least) {
                if let (true, token) = decided(item, Some(token), log) {
                    best = Some((item, token));
                }
            }
        }
        for &(item, _, _) in log {
            if above(item) && best.is_none_or(|(least, _)| item < least) {
                if let (true, token) = decided(item, None, log) {
                    best = Some((item, token));
                }
            }
        }
        let Some(held) = best else {
            return Ok(out);
        };
        if out.len() == 256 {
            return Err(CAPACITY_EXCEEDED);
        }
        out.push(held);
        last = Some(held.0);
    }
}

/// `sce:std/sync/changes_apply` against the body before it on random states
/// and logs: an item held and named, named and not held, held and not named,
/// added, modified and deleted in any order, now and then a state out of order
/// or with an item twice, a log whose token goes back or whose `op` is none of
/// the three; and at its bounds, 256 items and 256 rows, past the 256 items an
/// answer holds or within them. Red if an item is decided by its first row
/// rather than its last (`<=` made `<`), if an item of `state` the log
/// names is written too, or if the answer leaves ascending item order.
#[test]
fn changes_apply_answers_as_its_selecting_body() {
    let mut rng = Rng(0x5EED_5CA1_0001);
    let (mut held, mut refused) = (0, 0);
    for round in 0..30_000 {
        let items = 1 + rng.below(10);
        let mut state: Vec<Held> = Vec::new();
        let mut item = 0;
        for _ in 0..rng.below(7) {
            if rng.chance(85) {
                item += 1 + rng.below(3) as u64;
            }
            state.push((item, rng.below(20) as u64));
        }
        if rng.chance(5) {
            state.reverse();
        }
        let mut log: Vec<Change> = Vec::new();
        let mut token = 0;
        for _ in 0..rng.below(9) {
            if rng.chance(97) {
                token += rng.below(4) as u64;
            } else {
                token = u64::saturating_sub(token, 1);
            }
            let op = if rng.chance(98) {
                1 + rng.below(3) as u8
            } else {
                rng.below(5) as u8
            };
            log.push((rng.below(items + 4) as u64, op, token));
        }
        let earlier = applied_by_the_earlier_body(&state, &log);
        held += usize::from(earlier.as_ref().is_ok_and(|out| out.len() > 1));
        refused += usize::from(earlier.is_err());
        assert_eq!(
            applied(&state, &log),
            earlier,
            "round {round}: state {state:?}, log {log:?}"
        );
    }
    assert!(
        held > 10_000,
        "an answer of two items or more is judged often enough: {held}"
    );
    assert!(
        refused > 3_000,
        "an input is refused often enough to be judged: {refused}"
    );
    let mut rng = Rng(0x5EED_5CA1_0002);
    let mut within = 0;
    for round in 0..6 {
        let size = if round % 2 == 0 { 256 } else { 128 };
        let mut state: Vec<Held> = Vec::new();
        let mut item = 0;
        for _ in 0..size {
            item += 1 + rng.below(2) as u64;
            state.push((item, rng.below(1000) as u64));
        }
        let mut log: Vec<Change> = Vec::new();
        let mut token = 0;
        for _ in 0..256 {
            token += rng.below(3) as u64;
            let op = if round % 2 == 0 {
                1 + rng.below(3) as u8
            } else if rng.chance(50) {
                3
            } else {
                1 + rng.below(2) as u8
            };
            log.push((rng.below(item as usize + 64) as u64, op, token));
        }
        let earlier = applied_by_the_earlier_body(&state, &log);
        within += usize::from(earlier.is_ok());
        assert_eq!(
            applied(&state, &log),
            earlier,
            "round {round} at the bounds"
        );
    }
    assert_eq!(
        within, 3,
        "the rounds of 128 items fit the answer, those of 256 do not"
    );
}

// sce:std/merge/merkle_prune

/// A node of a digest: its depth, its prefix and its hash.
type Node = (u8, u64, u32);

/// The nodes `sce:std/merge/merkle_prune` keeps of `nodes`.
fn pruned(nodes: &[Node], keep: u32) -> Answer<Node> {
    let nodes: Vec<MerkleNodePayload> = nodes
        .iter()
        .map(|&(depth, prefix, hash)| MerkleNodePayload {
            depth,
            prefix,
            hash,
        })
        .collect();
    let mut out = <Inline as ListStorage>::empty_list();
    generated::merkle_prune::merkle_prune(&nodes, keep, &mut out)
        .map_err(|failure| failure.contract_name())?;
    Ok(out
        .as_slice()
        .iter()
        .map(|node: &MerkleNodePayload| (node.depth, node.prefix, node.hash))
        .collect())
}

/// The nodes kept as the body before the digest was read once kept them,
/// written here as it was: each node held to the order as it is met, then a
/// walk from it up to the root that counts, at each step, the siblings that
/// sort after it over the whole digest.
fn pruned_by_the_earlier_body(nodes: &[Node], keep: u32) -> Answer<Node> {
    if keep < 1 {
        return Err(PRECONDITION);
    }
    let mut out = Vec::new();
    let mut previous: Option<(u8, u64)> = None;
    for &node in nodes {
        let (depth, prefix, _) = node;
        if depth > 30 || previous.is_some_and(|before| (depth, prefix) <= before) {
            return Err(PRECONDITION);
        }
        previous = Some((depth, prefix));
        let (mut kept, mut d, mut p) = (true, depth, prefix);
        while kept && d >= 1 {
            let after = nodes
                .iter()
                .filter(|&&(at, other, _)| at == d && (d == 1 || other / 3 == p / 3) && other > p)
                .count();
            kept = after < keep as usize;
            p = if d >= 2 { p / 3 } else { 0 };
            d -= 1;
        }
        if kept {
            if out.len() == 2048 {
                return Err(CAPACITY_EXCEEDED);
            }
            out.push(node);
        }
    }
    Ok(out)
}

/// The hash a test gives the node at `depth` and `prefix`: any value, as long
/// as the answer carries it.
fn hash_of(depth: u8, prefix: u64) -> u32 {
    (prefix as u32).wrapping_mul(31) ^ u32::from(depth)
}

/// A list in ascending (depth, prefix), one of three shapes: nodes at a few
/// depths and prefixes, now and then a prefix at the top of its type; the
/// digests of a few changes a minute or so apart, each node of each path, now
/// and then with some of them left out; or nodes at any of the 31 depths.
fn digest_of(rng: &mut Rng) -> Vec<Node> {
    let mut keys: BTreeSet<(u8, u64)> = BTreeSet::new();
    match rng.below(3) {
        0 => {
            let (depths, prefixes) = (1 + rng.below(6), 1 + rng.below(12));
            for _ in 0..rng.below(20) {
                let depth = rng.below(depths) as u8;
                let prefix = if rng.chance(5) {
                    u64::MAX - rng.below(4) as u64
                } else {
                    rng.below(prefixes) as u64
                };
                keys.insert((depth, prefix));
            }
        }
        1 => {
            let base = rng.below(1000) as u64 * 1000;
            for _ in 0..rng.below(6) {
                let minute = base + rng.below(50) as u64;
                for depth in 0..=30u8 {
                    keys.insert((depth, minute / 3u64.pow(30 - u32::from(depth))));
                }
            }
            if rng.chance(30) {
                keys.retain(|_| !rng.chance(20));
            }
        }
        _ => {
            for _ in 0..rng.below(40) {
                let depth = rng.below(31) as u8;
                keys.insert((depth, rng.below(30) as u64));
            }
        }
    }
    keys.into_iter()
        .map(|(depth, prefix)| (depth, prefix, hash_of(depth, prefix)))
        .collect()
}

/// `sce:std/merge/merkle_prune` against the body before it on random lists:
/// digests whose every node has its parent, digests with nodes left out, so an
/// ancestor is often no node, nodes at all depths, prefixes at the top of their
/// type, a node given twice, and every `keep` from 0 to past any sibling count;
/// then digests of forty changes over the whole clock, about a thousand
/// nodes, at `keep` 1 and 2. Red if the siblings after a node are read past
/// the next two, or if an ancestor's place is the first prefix at or above it
/// rather than above it (a node then reads as its own ancestor's sibling).
#[test]
fn merkle_prune_answers_as_its_counting_body() {
    let mut rng = Rng(0x5EED_3E2C_0001);
    let (mut dropped, mut refused) = (0, 0);
    for round in 0..6_000 {
        let mut nodes = digest_of(&mut rng);
        if rng.chance(4) && nodes.len() > 1 {
            let again = nodes[rng.below(nodes.len())];
            nodes.push(again);
        }
        let keep = [1, 1, 2, 2, 3, 0, 1000][rng.below(7)];
        let earlier = pruned_by_the_earlier_body(&nodes, keep);
        dropped += usize::from(earlier.as_ref().is_ok_and(|out| out.len() < nodes.len()));
        refused += usize::from(earlier.is_err());
        assert_eq!(
            pruned(&nodes, keep),
            earlier,
            "round {round}: nodes {nodes:?}, keep {keep}"
        );
    }
    assert!(
        dropped > 1_000,
        "a node is dropped often enough to be judged: {dropped}"
    );
    assert!(
        refused > 600,
        "a list is refused often enough to be judged: {refused}"
    );
    for keep in [1, 2] {
        let nodes = digest_of_changes(&mut rng, 40);
        assert!(nodes.len() > 800, "{} nodes", nodes.len());
        assert_eq!(
            pruned(&nodes, keep),
            pruned_by_the_earlier_body(&nodes, keep),
            "forty changes over the whole clock, keep {keep}"
        );
    }
}

/// The digest of `changes` random changes over the whole clock: each node of
/// each change's path, from the root to depth 30.
fn digest_of_changes(rng: &mut Rng, changes: usize) -> Vec<Node> {
    let mut keys: BTreeSet<(u8, u64)> = BTreeSet::new();
    for _ in 0..changes {
        let minute = rng.step() % 153_722_867_280_912;
        for depth in 0..=30u8 {
            keys.insert((depth, minute / 3u64.pow(30 - u32::from(depth))));
        }
    }
    keys.into_iter()
        .map(|(depth, prefix)| (depth, prefix, hash_of(depth, prefix)))
        .collect()
}

/// A digest of more nodes than the answer holds (`merge_digest`, 2048) is
/// pruned as the earlier body pruned it when the nodes it keeps fit: at
/// `keep` 1 at most one node of each depth, at `keep` 2 whatever the earlier
/// body kept, and every node at a `keep` above any sibling count, which fails
/// `capacity-exceeded` as it did. Red if the body holds a list of the
/// digest's nodes in a bound of the answer's, which fails the digest itself.
///
/// One answer differs from the earlier body's, on purpose: a list that is no
/// digest fails `precondition` before a node is decided, where the earlier
/// body judged each node as it met it and so failed `capacity-exceeded`
/// first when more than 2048 nodes were kept before the one out of order.
#[test]
fn merkle_prune_prunes_a_digest_longer_than_its_answer() {
    let mut rng = Rng(0x5EED_3E2C_0002);
    let nodes = digest_of_changes(&mut rng, 120);
    assert!(nodes.len() > 2048, "{} nodes", nodes.len());
    let one = pruned(&nodes, 1);
    assert!(
        one.as_ref()
            .is_ok_and(|out| !out.is_empty() && out.len() <= 31),
        "at most one node of each depth is kept: {one:?}"
    );
    assert_eq!(
        one,
        pruned_by_the_earlier_body(&nodes, 1),
        "keep 1 over {} nodes",
        nodes.len()
    );
    assert_eq!(
        pruned(&nodes, 2),
        pruned_by_the_earlier_body(&nodes, 2),
        "keep 2 over {} nodes",
        nodes.len()
    );
    assert_eq!(pruned(&nodes, u32::MAX), Err(CAPACITY_EXCEEDED));
    assert_eq!(
        pruned_by_the_earlier_body(&nodes, u32::MAX),
        Err(CAPACITY_EXCEEDED)
    );
    let mut broken = nodes.clone();
    broken.push(nodes[nodes.len() - 1]);
    assert_eq!(pruned(&broken, 1), Err(PRECONDITION));
    assert_eq!(pruned(&broken, u32::MAX), Err(PRECONDITION));
}

// sce:std/merge/undo_field_plan

/// A write of a field, as `field_version` holds it.
#[derive(Clone, Copy, Debug)]
struct Write {
    entity: u64,
    field: u32,
    wall: i64,
    counter: u32,
    node: u64,
    arrival: u64,
    batch: u64,
    origin: u8,
    reverts: u64,
    value_wall: i64,
    value_counter: u32,
    value_node: u64,
}

impl Write {
    /// Which of two writes came later, by their stamps.
    fn stamp_order(&self, other: &Write) -> Ordering {
        (self.wall, self.counter, self.node).cmp(&(other.wall, other.counter, other.node))
    }

    fn same_field(&self, other: &Write) -> bool {
        self.entity == other.entity && self.field == other.field
    }
}

/// A step of a plan, as `undo_step` holds it: the field, the verdict, the
/// stamp to restore and the winner's stamp.
type Step = (u64, u32, u8, i64, u32, u64, i64, u32, u64);

/// The plan `sce:std/merge/undo_field_plan` makes to undo `batch` over
/// `versions`.
fn planned(versions: &[Write], batch: u64, floor: u64) -> Answer<Step> {
    let versions: Vec<FieldVersionPayload> = versions
        .iter()
        .map(|w| FieldVersionPayload {
            entity_id: w.entity,
            field_id: w.field,
            wall_time: w.wall,
            counter: w.counter,
            node_id: w.node,
            arrival: w.arrival,
            batch_id: w.batch,
            origin: w.origin,
            reverts_batch: w.reverts,
            value_wall_time: w.value_wall,
            value_counter: w.value_counter,
            value_node_id: w.value_node,
        })
        .collect();
    let mut out = <Inline as ListStorage>::empty_list();
    generated::undo_field_plan::undo_field_plan(&versions, batch, floor, &mut out)
        .map_err(|failure| failure.contract_name())?;
    Ok(out
        .as_slice()
        .iter()
        .map(|step: &UndoStepPayload| {
            (
                step.entity_id,
                step.field_id,
                step.verdict,
                step.restore_wall_time,
                step.restore_counter,
                step.restore_node_id,
                step.winner_wall_time,
                step.winner_counter,
                step.winner_node_id,
            )
        })
        .collect())
}

/// The plan as the body before the batch's writes were read once made it,
/// written here as it was: every version walked for the batch's writes, and
/// for each one every version again for an earlier write of the batch to the
/// same field, then the field's winner and the write before the batch's first.
fn planned_by_the_earlier_body(versions: &[Write], batch: u64, floor: u64) -> Answer<Step> {
    if batch == 0 || versions.iter().filter(|v| v.batch == batch).count() > 256 {
        return Err(PRECONDITION);
    }
    let mut out = Vec::new();
    for v in versions.iter().filter(|v| v.batch == batch) {
        let first = !versions
            .iter()
            .any(|u| u.batch == batch && u.same_field(v) && u.stamp_order(v) == Ordering::Less);
        if !first {
            continue;
        }
        let mut winner: Option<Write> = None;
        let mut base: Option<Write> = None;
        for w in versions.iter().filter(|w| w.same_field(v)) {
            if winner.is_none_or(|win| w.stamp_order(&win) == Ordering::Greater) {
                winner = Some(*w);
            }
            if w.stamp_order(v) == Ordering::Less
                && base.is_none_or(|below| w.stamp_order(&below) == Ordering::Greater)
            {
                base = Some(*w);
            }
        }
        let winner = winner.expect("the write itself is of its field");
        let (code, restore) = if v.arrival <= floor {
            (3, (0, 0, 0))
        } else if winner.origin == 2 && winner.reverts == batch {
            (2, (0, 0, 0))
        } else if winner.batch == batch {
            (
                0,
                base.map_or((0, 0, 0), |below| {
                    (below.value_wall, below.value_counter, below.value_node)
                }),
            )
        } else {
            (1, (0, 0, 0))
        };
        let shown = if code == 1 {
            (winner.wall, winner.counter, winner.node)
        } else {
            (0, 0, 0)
        };
        out.push((
            v.entity, v.field, code, restore.0, restore.1, restore.2, shown.0, shown.1, shown.2,
        ));
    }
    Ok(out)
}

/// A history of up to eleven writes over a few entities and fields, with
/// stamps close enough to meet, a wall time below 0 among them, and batches,
/// undos and arrivals at random.
fn versions_of(rng: &mut Rng) -> Vec<Write> {
    let (entities, fields) = (1 + rng.below(3), 1 + rng.below(3));
    (0..rng.below(12))
        .map(|_| Write {
            entity: rng.below(entities) as u64,
            field: rng.below(fields) as u32,
            wall: rng.below(6) as i64 - 1,
            counter: rng.below(3) as u32,
            node: rng.below(3) as u64,
            arrival: rng.below(20) as u64,
            batch: rng.below(4) as u64,
            origin: rng.below(3) as u8,
            reverts: rng.below(4) as u64,
            value_wall: rng.below(100) as i64,
            value_counter: rng.below(3) as u32,
            value_node: rng.below(5) as u64,
        })
        .collect()
}

/// `sce:std/merge/undo_field_plan` against the body before it on random
/// histories, every verdict among the answers, a batch of 0 and histories that
/// meet in their stamps; then histories of 1024 writes whose batch wrote 256
/// times, the most it may, and 257 times. Red if a write of another batch
/// counts as an earlier write of the batch (a step goes missing), if the
/// batch's writes are not taken in the order the history holds them, or if
/// the winner is sought among the batch's writes alone.
#[test]
fn undo_field_plan_answers_as_its_rescanning_body() {
    let mut rng = Rng(0x5EED_D0F1_0001);
    let mut verdicts = [0usize; 4];
    let mut refused = 0;
    for round in 0..20_000 {
        let versions = versions_of(&mut rng);
        let batch = rng.below(4) as u64;
        let floor = rng.below(10) as u64;
        let earlier = planned_by_the_earlier_body(&versions, batch, floor);
        match &earlier {
            Ok(steps) => {
                for step in steps {
                    verdicts[usize::from(step.2)] += 1;
                }
            }
            Err(_) => refused += 1,
        }
        assert_eq!(
            planned(&versions, batch, floor),
            earlier,
            "round {round}: versions {versions:?}, batch {batch}, floor {floor}"
        );
    }
    assert!(
        verdicts[0] > 3_000 && verdicts[1] > 2_000 && verdicts[2] > 400 && verdicts[3] > 2_000,
        "every verdict is judged often enough: {verdicts:?}"
    );
    assert!(
        refused > 2_500,
        "a batch of 0 is refused often enough: {refused}"
    );
    for written in [256, 257] {
        let versions: Vec<Write> = (0..1024u64)
            .map(|at| Write {
                entity: at % 7,
                field: (at % 5) as u32,
                wall: (at / 3) as i64,
                counter: (at % 3) as u32,
                node: at % 2,
                arrival: at % 11,
                batch: if at < written { 9 } else { at % 9 },
                origin: (at % 3) as u8,
                reverts: at % 10,
                value_wall: at as i64,
                value_counter: (at % 4) as u32,
                value_node: at,
            })
            .collect();
        assert_eq!(
            planned(&versions, 9, 4),
            planned_by_the_earlier_body(&versions, 9, 4),
            "a history of 1024 writes, {written} of them the batch's"
        );
    }
}
