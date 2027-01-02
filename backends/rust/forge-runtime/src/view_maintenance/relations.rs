// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document of relations, maintained by each change of its tuples
//! (docs/adr/0151, D4 and D5): the perfect model of its rules, the strata in
//! order, each the least fixed point of its rules over the strata before it
//! (Apt, Blair and Walker 1988; Przymusinski 1988).
//!
//! A tuple says `object_type:object_id#relation@subject`, its subject a
//! principal (`subject_type:subject_id`, its `subject_relation` empty) or a
//! set of them (`subject_type:subject_id#subject_relation`). A relation's rules
//! are Zanzibar's rewrites (Pang et al. 2019): the subjects of its own tuples, a
//! set of principals expanded through a relation its `direct` names; another
//! relation of the same object; the relation `then` of each object its tuples
//! of `relation` name; an intersection; and an exclusion, of what the strata
//! before it derive.
//!
//! A change is kept by delete and rederive (Gupta, Mumick and Subrahmanian
//! 1993), stratum by stratum in their order. The facts a change may move are
//! found from what it is: a tuple moves the facts of the relations that read
//! the tuples of its object and relation, and a fact moves the facts that read
//! it, each found through an index of the tuples by their object or by their
//! subject. In a stratum, every such fact that holds is deleted, and with it
//! every fact of the stratum that reads a deleted one, until none more is; then
//! each deleted fact and each such fact that does not hold is derived again
//! where its rules derive it from what holds, and every fact that reads one
//! derived is tried in turn, until none more is. Since a stratum reads what it
//! excludes from the strata before it alone, each stratum's rules are monotone
//! in its own facts, and what is left is the least fixed point over the strata
//! before it. So a change reads the facts it reaches, through the tuples that
//! reach them, and nothing else: a deleted tuple costs what it reaches, which
//! may be much of a fixed point, and nothing it does not reach (D4).
//!
//! A tuple whose subject is of the type `everyone`, its identity the zero or the
//! empty value of its type, names every principal there is (docs/adr/0194, the
//! amendment of 2026-12-27, A3), where the direct term that reads it admits it. What
//! it derives is a fact of one principal that no viewer is, carried by the rules
//! as any other; the build refuses the rule that would read it other than as a
//! member of a union, so no fact of everyone takes one of a principal away.
//!
//! A fact is decided at one object and one principal by the rules of its
//! relation read at that point, so the rederivation reads the tuples on that
//! object and the facts they name, no relation whole.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use super::atom::Atom;
use super::viewers::KeptViewers;
use super::work::ViewWork;

/// A principal: its type and its identity.
pub type Principal = (String, Atom);

/// Who a viewer of a view is: the principal a viewer names, as a tuple names its
/// subject, and the viewer a principal is.
pub trait ViewerOf {
    /// The principal `viewer` is.
    fn principal(&self, viewer: &Atom) -> Principal;

    /// The viewer `principal` is, where it may be one of the view.
    fn viewer(&self, principal: &Principal) -> Option<Atom>;
}

/// The one type every viewer of the view is of, `person` or `instance`: a viewer is
/// its identity.
impl ViewerOf for str {
    fn principal(&self, viewer: &Atom) -> Principal {
        (String::from(self), viewer.clone())
    }

    fn viewer(&self, (ty, id): &Principal) -> Option<Atom> {
        (ty == self).then(|| id.clone())
    }
}

/// The kinds of principal a viewer of the view is one of (docs/adr/0194, the
/// amendment of 2026-12-27, A2): a viewer is a record of the place of its kind
/// among them and its identity, so two of one identity and two kinds are two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewerKinds(pub &'static [&'static str]);

impl ViewerKinds {
    /// The place of `kind`, where it is one of them.
    pub fn place(&self, kind: &str) -> Option<usize> {
        self.0.iter().position(|named| *named == kind)
    }

    /// The viewer of the kind at `place` and the identity `id`.
    pub fn atom(&self, place: usize, id: Atom) -> Atom {
        Atom::record([Atom::Integer(place as i128), id])
    }
}

impl ViewerOf for ViewerKinds {
    fn principal(&self, viewer: &Atom) -> Principal {
        let place: usize = viewer.part(0).as_integer();
        (String::from(self.0[place]), viewer.part(1).clone())
    }

    fn viewer(&self, (ty, id): &Principal) -> Option<Atom> {
        self.place(ty).map(|place| self.atom(place, id.clone()))
    }
}

/// The principal `viewer` is, of a view whose viewers are `of`.
pub fn principal<V: ViewerOf + ?Sized>(of: &V, viewer: &Atom) -> Principal {
    of.principal(viewer)
}

/// The type of the subject that is every principal there is.
const EVERYONE: &str = "everyone";

/// Every principal there is, as a fact names it.
fn everyone() -> Principal {
    (String::from(EVERYONE), Atom::Absent)
}

/// Whether `principal`, of a fact, is every principal there is.
fn is_everyone(principal: &Principal) -> bool {
    principal.0 == EVERYONE
}

/// The principal a tuple names by the type `ty` and the identity `id`: itself,
/// or everyone; `None` where it says everyone with an identity that is not the
/// blank one, which names nobody.
fn subject(ty: &str, id: &Atom) -> Option<Principal> {
    if ty != EVERYONE {
        return Some((String::from(ty), id.clone()));
    }
    let blank = match id {
        Atom::Integer(number) => *number == 0,
        Atom::Text(text) => text.is_empty(),
        Atom::Bytes(bytes) => bytes.is_empty(),
        Atom::Absent
        | Atom::Truth(_)
        | Atom::Float32(_)
        | Atom::Float64(_)
        | Atom::Decimal { .. }
        | Atom::List(_)
        | Atom::Record(_) => false,
    };
    blank.then(everyone)
}

/// The viewer a circuit that keeps everyone's rows once gives `change` to, and whether
/// it now stands there: everyone, the absent value, or the principal of the change
/// where it is one of `viewers`, who are `of`.
pub fn viewer_of<V: ViewerOf + ?Sized>(
    change: &PairChange,
    of: &V,
    viewers: &KeptViewers,
) -> Option<(Atom, bool)> {
    let viewer = if is_everyone(&change.principal) {
        Atom::Absent
    } else {
        of.viewer(&change.principal)
            .filter(|viewer| viewers.contains(viewer))?
    };
    Some((viewer, change.holds))
}

/// The changes of what the relations derive one change of their tuples gives.
pub type PairChanges = Vec<PairChange>;

/// One relation tuple (D5).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tuple {
    pub object_type: String,
    pub object_id: Atom,
    pub relation: String,
    pub subject_type: String,
    pub subject_id: Atom,
    /// The relation of the set of principals the subject is; empty where the
    /// subject is a principal.
    pub subject_relation: String,
}

/// One relation of an object type and its rewrite, as a document's plan
/// prints it.
#[derive(Debug, Clone, Copy)]
pub struct RelationRule {
    pub object: &'static str,
    pub name: &'static str,
    pub rewrite: Rewrite,
}

/// A rewrite: its terms united, or intersected, less what `excluded` derives.
#[derive(Debug, Clone, Copy)]
pub struct Rewrite {
    pub intersect: bool,
    pub terms: &'static [RewriteTerm],
    pub excluded: Option<&'static Rewrite>,
}

/// One term of a rewrite (Zanzibar's `_this`, computed userset and tuple to
/// userset, and an intersection).
#[derive(Debug, Clone, Copy)]
pub enum RewriteTerm {
    /// The subjects of the relation's own tuples on the object, a set of
    /// principals expanded through one of `subjects`, each an object type
    /// and a relation, and everyone where `everyone` admits it.
    Direct {
        subjects: &'static [(&'static str, &'static str)],
        everyone: bool,
    },
    /// The subjects of another relation of the same object.
    Computed { relation: &'static str },
    /// The subjects of the relation `then` of each object the tuples of
    /// `relation` on this object name.
    Through {
        relation: &'static str,
        then: &'static str,
    },
    /// The subjects every one of its terms derives.
    All(Rewrite),
}

/// A change of what a relation derives: the principal `principal` stands in
/// the relation at `relation` (its place among the document's rules) to the
/// object `object` where `holds`, and has stopped where not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairChange {
    pub relation: usize,
    pub object: Atom,
    pub principal: Principal,
    pub holds: bool,
}

/// One end of a tuple: a type, an identity and a relation, the object's
/// relation or the set relation of a subject, empty for a principal.
type Side = (String, Atom, String);

/// A fact: a relation, by its place, an object and a principal.
type Fact = (usize, Atom, Principal);

/// The facts each relation has lost in one change, by its place and then by
/// object.
type Lost = Vec<BTreeMap<Atom, BTreeSet<Principal>>>;

fn side(ty: &str, id: &Atom, relation: &str) -> Side {
    (String::from(ty), id.clone(), String::from(relation))
}

/// What a relation's rewrite reads, wherever in it, an exclusion included.
#[derive(Debug, Clone, Default)]
struct Reads {
    /// Whether a direct term reads the relation's own tuples.
    direct: bool,
    /// Each set of principals a direct term expands a subject through.
    sets: Vec<(&'static str, &'static str)>,
    /// Each through, its relation and its `then`.
    throughs: Vec<(&'static str, &'static str)>,
    /// Each relation of the same object a computed term reads.
    computed: Vec<&'static str>,
}

impl Reads {
    fn of(rewrite: &Rewrite) -> Self {
        let mut reads = Self::default();
        reads.add(rewrite);
        reads
    }

    fn add(&mut self, rewrite: &Rewrite) {
        for term in rewrite.terms {
            match term {
                RewriteTerm::Direct { subjects, .. } => {
                    self.direct = true;
                    for set in subjects.iter() {
                        if !self.sets.contains(set) {
                            self.sets.push(*set);
                        }
                    }
                }
                RewriteTerm::Computed { relation } => {
                    if !self.computed.contains(relation) {
                        self.computed.push(*relation);
                    }
                }
                RewriteTerm::Through { relation, then } => {
                    if !self.throughs.contains(&(*relation, *then)) {
                        self.throughs.push((*relation, *then));
                    }
                }
                RewriteTerm::All(inner) => self.add(inner),
            }
        }
        if let Some(excluded) = rewrite.excluded {
            self.add(excluded);
        }
    }
}

/// The relations a document derives, kept as its tuples change.
#[derive(Debug, Clone)]
pub struct Relations {
    rules: &'static [RelationRule],
    reads: Vec<Reads>,
    /// The stratum of each relation.
    stratum: Vec<usize>,
    /// The relations of each stratum, by their places.
    strata: Vec<Vec<usize>>,
    /// The tuples, each subject by the object end it is on.
    by_object: BTreeMap<Side, BTreeSet<Side>>,
    /// The tuples, each object end by the subject it names.
    by_subject: BTreeMap<Side, BTreeSet<Side>>,
    /// What each relation derives, each object with its principals.
    pairs: Vec<BTreeMap<Atom, BTreeSet<Principal>>>,
    /// The same, each principal with its objects.
    principals: Vec<BTreeMap<Principal, BTreeSet<Atom>>>,
}

impl Relations {
    /// No tuple, under the rules `rules` evaluated in the strata `strata`, each
    /// the places of its relations among `rules`, a relation after every one
    /// it excludes from (the build's plan, docs/adr/0151, D5).
    pub fn new(rules: &'static [RelationRule], strata: &'static [&'static [usize]]) -> Self {
        let mut stratum = alloc::vec![0; rules.len()];
        for (at, places) in strata.iter().enumerate() {
            for &place in places.iter() {
                stratum[place] = at;
            }
        }
        Self {
            rules,
            reads: rules.iter().map(|rule| Reads::of(&rule.rewrite)).collect(),
            stratum,
            strata: strata.iter().map(|places| places.to_vec()).collect(),
            by_object: BTreeMap::new(),
            by_subject: BTreeMap::new(),
            pairs: alloc::vec![BTreeMap::new(); rules.len()],
            principals: alloc::vec![BTreeMap::new(); rules.len()],
        }
    }

    /// The place of the relation `name` of the objects of `object` among the
    /// rules.
    pub fn relation(&self, object: &str, name: &str) -> Option<usize> {
        self.rules
            .iter()
            .position(|rule| rule.object == object && rule.name == name)
    }

    /// Whether `principal` stands in the relation at `relation` to `object`.
    pub fn holds(&self, relation: usize, object: &Atom, principal: &Principal) -> bool {
        self.pairs[relation]
            .get(object)
            .is_some_and(|held| held.contains(principal))
    }

    /// Whether `principal`, or everyone, stands in the relation at `relation` to
    /// `object`, the value a read names of a parameter (docs/adr/0194, the amendment of
    /// 2026-12-27, A4). Both are asked and counted, whichever stands.
    pub fn names(
        &self,
        relation: usize,
        object: &Atom,
        principal: &Principal,
        work: &mut ViewWork,
    ) -> bool {
        work.count_read(2);
        let own = self.holds(relation, object, principal);
        let everyones = self.holds(relation, object, &everyone());
        own || everyones
    }

    /// Every object `principal`, or everyone, stands in the relation at
    /// `relation` to, those of the principal first and each side in the order of
    /// D2; an object of both comes twice. Each is counted as read.
    pub fn objects(
        &self,
        relation: usize,
        principal: &Principal,
        work: &mut ViewWork,
    ) -> Vec<Atom> {
        let of = |principal: &Principal| {
            self.principals[relation]
                .get(principal)
                .into_iter()
                .flatten()
                .cloned()
        };
        let objects: Vec<Atom> = of(principal).chain(of(&everyone())).collect();
        work.count_read(objects.len() as u64);
        objects
    }

    /// Every object `principal` itself stands in the relation at `relation` to, in
    /// the order of D2, without those everyone does: what a circuit that keeps
    /// everyone's rows once gives a viewer. Each is counted as read.
    pub fn own_objects(
        &self,
        relation: usize,
        principal: &Principal,
        work: &mut ViewWork,
    ) -> Vec<Atom> {
        let objects: Vec<Atom> = self.principals[relation]
            .get(principal)
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        work.count_read(objects.len() as u64);
        objects
    }

    /// The viewers kept, who are `of`, that `change` may have given an object or
    /// taken it from, each with whether it, or everyone, stands in the change's
    /// relation to the object now: the principal of the change where it is one of
    /// `viewers`, and every one of them where the change is of everyone. Each is
    /// counted as read.
    pub fn standing<V: ViewerOf + ?Sized>(
        &self,
        change: &PairChange,
        of: &V,
        viewers: &KeptViewers,
        work: &mut ViewWork,
    ) -> Vec<(Atom, bool)> {
        let everyone = is_everyone(&change.principal);
        let to_everyone = if everyone {
            change.holds
        } else {
            self.holds(change.relation, &change.object, &self::everyone())
        };
        let one = (!everyone)
            .then_some(&change.principal)
            .and_then(|principal| of.viewer(principal))
            .filter(|viewer| viewers.contains(viewer));
        let all = everyone.then(|| viewers.iter().cloned());
        let reached: Vec<(Atom, bool)> = one
            .into_iter()
            .chain(all.into_iter().flatten())
            .map(|viewer| {
                let stands = to_everyone
                    || self.holds(change.relation, &change.object, &of.principal(&viewer));
                (viewer, stands)
            })
            .collect();
        work.count_read(reached.len() as u64);
        reached
    }

    /// Take in one step's change of the tuples: `removed` leave and `added`
    /// come, a tuple not there or there already changing nothing. Gives the
    /// facts that change, each once, in the order of the strata; each counted
    /// as written.
    pub fn apply(
        &mut self,
        removed: &[Tuple],
        added: &[Tuple],
        work: &mut ViewWork,
    ) -> PairChanges {
        let mut changed: Vec<&Tuple> = Vec::new();
        for tuple in removed {
            if self.untuple(tuple) {
                changed.push(tuple);
            }
        }
        for tuple in added {
            if self.tuple(tuple) {
                changed.push(tuple);
            }
        }
        let mut out: Vec<PairChange> = Vec::new();
        if changed.is_empty() {
            return out;
        }
        let mut lost: Lost = alloc::vec![BTreeMap::new(); self.rules.len()];
        for s in 0..self.strata.len() {
            let mut candidates: BTreeSet<Fact> = BTreeSet::new();
            for tuple in &changed {
                self.tuple_candidates(tuple, s, &lost, &mut candidates, work);
            }
            for change in &out {
                self.dependents(
                    change.relation,
                    &change.object,
                    &change.principal,
                    s,
                    &mut candidates,
                    work,
                );
            }
            let changes = self.settle(s, candidates, work);
            for change in &changes {
                if !change.holds {
                    lost[change.relation]
                        .entry(change.object.clone())
                        .or_default()
                        .insert(change.principal.clone());
                }
            }
            out.extend(changes);
        }
        work.count_written(out.len() as u64);
        out
    }

    /// Delete and rederive the facts of the stratum `s` from `candidates`,
    /// the facts of it a change may move, and give what changed.
    fn settle(
        &mut self,
        s: usize,
        candidates: BTreeSet<Fact>,
        work: &mut ViewWork,
    ) -> Vec<PairChange> {
        let mut deleted: BTreeSet<Fact> = BTreeSet::new();
        let mut stack: Vec<Fact> = Vec::new();
        for fact in &candidates {
            if self.held(fact) && deleted.insert(fact.clone()) {
                stack.push(fact.clone());
            }
        }
        while let Some((relation, object, principal)) = stack.pop() {
            let mut next = BTreeSet::new();
            self.dependents(relation, &object, &principal, s, &mut next, work);
            for fact in next {
                if self.held(&fact) && deleted.insert(fact.clone()) {
                    stack.push(fact);
                }
            }
        }
        for fact in &deleted {
            self.unpair(fact);
        }
        let mut derived: BTreeSet<Fact> = BTreeSet::new();
        let mut stack: Vec<Fact> = deleted.iter().cloned().collect();
        stack.extend(
            candidates
                .into_iter()
                .filter(|fact| !deleted.contains(fact)),
        );
        while let Some(fact) = stack.pop() {
            if self.held(&fact) || !self.derives(&fact, work) {
                continue;
            }
            self.pair(&fact);
            let mut next = BTreeSet::new();
            self.dependents(fact.0, &fact.1, &fact.2, s, &mut next, work);
            derived.insert(fact);
            stack.extend(next.into_iter().filter(|other| !self.held(other)));
        }
        let mut changes = Vec::new();
        for (relation, object, principal) in &deleted {
            if !derived.contains(&(*relation, object.clone(), principal.clone())) {
                changes.push(PairChange {
                    relation: *relation,
                    object: object.clone(),
                    principal: principal.clone(),
                    holds: false,
                });
            }
        }
        for fact in derived {
            if !deleted.contains(&fact) {
                let (relation, object, principal) = fact;
                changes.push(PairChange {
                    relation,
                    object,
                    principal,
                    holds: true,
                });
            }
        }
        changes
    }

    /// The facts of the stratum `s` whose rules read the tuple `tuple`: of a
    /// relation that reads its object's tuples of its relation, at its object,
    /// each with its subject where that is a principal, and with each
    /// principal of the set it names where a rule expands it, as the relation
    /// it names holds now and as it held before this change took what it lost
    /// from a stratum before `s` (`lost`).
    fn tuple_candidates(
        &self,
        tuple: &Tuple,
        s: usize,
        lost: &Lost,
        out: &mut BTreeSet<Fact>,
        work: &mut ViewWork,
    ) {
        for &r in &self.strata[s] {
            let rule = &self.rules[r];
            if rule.object != tuple.object_type.as_str() {
                continue;
            }
            let reads = &self.reads[r];
            if reads.direct && rule.name == tuple.relation.as_str() {
                if tuple.subject_relation.is_empty() {
                    if let Some(principal) = subject(&tuple.subject_type, &tuple.subject_id) {
                        out.insert((r, tuple.object_id.clone(), principal));
                    }
                } else if reads.sets.iter().any(|&(object, name)| {
                    object == tuple.subject_type.as_str() && name == tuple.subject_relation.as_str()
                }) {
                    if let Some(q) = self.relation(&tuple.subject_type, &tuple.subject_relation) {
                        for principal in self.principals_of(q, &tuple.subject_id, s, lost, work) {
                            out.insert((r, tuple.object_id.clone(), principal));
                        }
                    }
                }
            }
            if !tuple.subject_relation.is_empty() {
                continue;
            }
            for &(relation, then) in &reads.throughs {
                if relation != tuple.relation.as_str() {
                    continue;
                }
                if let Some(q) = self.relation(&tuple.subject_type, then) {
                    for principal in self.principals_of(q, &tuple.subject_id, s, lost, work) {
                        out.insert((r, tuple.object_id.clone(), principal));
                    }
                }
            }
        }
    }

    /// Each principal the relation at `q` holds of `id` now, and, where `q` is
    /// of a stratum before `s`, each it held before this change.
    fn principals_of(
        &self,
        q: usize,
        id: &Atom,
        s: usize,
        lost: &Lost,
        work: &mut ViewWork,
    ) -> Vec<Principal> {
        let mut all: Vec<Principal> = Vec::new();
        if let Some(held) = self.pairs[q].get(id) {
            work.count_read(held.len() as u64);
            all.extend(held.iter().cloned());
        }
        if self.stratum[q] < s {
            if let Some(gone) = lost[q].get(id) {
                work.count_read(gone.len() as u64);
                all.extend(gone.iter().cloned());
            }
        }
        all
    }

    /// The facts of the stratum `s` whose rules read the fact
    /// `(q, object, principal)`: of a relation of the same object that
    /// computes it, at the same object; and of a relation that expands a set
    /// through it or reads it through, at each object of a tuple whose subject
    /// is `object`, with the same principal.
    fn dependents(
        &self,
        q: usize,
        object: &Atom,
        principal: &Principal,
        s: usize,
        out: &mut BTreeSet<Fact>,
        work: &mut ViewWork,
    ) {
        let read = &self.rules[q];
        for &r in &self.strata[s] {
            let rule = &self.rules[r];
            let reads = &self.reads[r];
            if rule.object == read.object && reads.computed.contains(&read.name) {
                out.insert((r, object.clone(), principal.clone()));
            }
            if reads.sets.contains(&(read.object, read.name)) {
                if let Some(ends) = self.by_subject.get(&side(read.object, object, read.name)) {
                    for (object_type, at, relation) in ends {
                        work.count_read(1);
                        if object_type.as_str() == rule.object && relation.as_str() == rule.name {
                            out.insert((r, at.clone(), principal.clone()));
                        }
                    }
                }
            }
            for &(through, then) in &reads.throughs {
                if then != read.name {
                    continue;
                }
                if let Some(ends) = self.by_subject.get(&side(read.object, object, "")) {
                    for (object_type, at, relation) in ends {
                        work.count_read(1);
                        if object_type.as_str() == rule.object && relation.as_str() == through {
                            out.insert((r, at.clone(), principal.clone()));
                        }
                    }
                }
            }
        }
    }

    fn held(&self, fact: &Fact) -> bool {
        self.holds(fact.0, &fact.1, &fact.2)
    }

    /// Whether the rules of the fact's relation derive it from what holds.
    fn derives(&self, fact: &Fact, work: &mut ViewWork) -> bool {
        let (relation, object, principal) = fact;
        self.rewrite_holds(
            *relation,
            &self.rules[*relation].rewrite,
            object,
            principal,
            work,
        )
    }

    fn rewrite_holds(
        &self,
        r: usize,
        rewrite: &Rewrite,
        object: &Atom,
        principal: &Principal,
        work: &mut ViewWork,
    ) -> bool {
        let combined = if rewrite.intersect {
            !rewrite.terms.is_empty()
                && rewrite
                    .terms
                    .iter()
                    .all(|term| self.term_holds(r, term, object, principal, work))
        } else {
            rewrite
                .terms
                .iter()
                .any(|term| self.term_holds(r, term, object, principal, work))
        };
        combined
            && !rewrite
                .excluded
                .is_some_and(|excluded| self.rewrite_holds(r, excluded, object, principal, work))
    }

    fn term_holds(
        &self,
        r: usize,
        term: &RewriteTerm,
        object: &Atom,
        principal: &Principal,
        work: &mut ViewWork,
    ) -> bool {
        let rule = &self.rules[r];
        match term {
            RewriteTerm::All(inner) => self.rewrite_holds(r, inner, object, principal, work),
            RewriteTerm::Direct { subjects, everyone } => {
                let Some(ends) = self.by_object.get(&side(rule.object, object, rule.name)) else {
                    return false;
                };
                ends.iter().any(|(subject_type, subject_id, set)| {
                    work.count_read(1);
                    if set.is_empty() {
                        return if is_everyone(principal) {
                            *everyone
                                && subject(subject_type, subject_id).as_ref() == Some(principal)
                        } else {
                            *subject_type == principal.0 && *subject_id == principal.1
                        };
                    }
                    subjects
                        .iter()
                        .any(|&(o, n)| o == subject_type.as_str() && n == set.as_str())
                        && self
                            .relation(subject_type, set)
                            .is_some_and(|q| self.holds(q, subject_id, principal))
                })
            }
            RewriteTerm::Computed { relation } => self
                .relation(rule.object, relation)
                .is_some_and(|q| self.holds(q, object, principal)),
            RewriteTerm::Through { relation, then } => {
                let Some(ends) = self.by_object.get(&side(rule.object, object, relation)) else {
                    return false;
                };
                ends.iter().any(|(subject_type, subject_id, set)| {
                    work.count_read(1);
                    set.is_empty()
                        && self
                            .relation(subject_type, then)
                            .is_some_and(|q| self.holds(q, subject_id, principal))
                })
            }
        }
    }

    fn pair(&mut self, fact: &Fact) {
        let (relation, object, principal) = fact;
        self.pairs[*relation]
            .entry(object.clone())
            .or_default()
            .insert(principal.clone());
        self.principals[*relation]
            .entry(principal.clone())
            .or_default()
            .insert(object.clone());
    }

    fn unpair(&mut self, fact: &Fact) {
        let (relation, object, principal) = fact;
        if let Some(held) = self.pairs[*relation].get_mut(object) {
            held.remove(principal);
            if held.is_empty() {
                self.pairs[*relation].remove(object);
            }
        }
        if let Some(held) = self.principals[*relation].get_mut(principal) {
            held.remove(object);
            if held.is_empty() {
                self.principals[*relation].remove(principal);
            }
        }
    }

    /// Hold `tuple`; whether it was not held.
    fn tuple(&mut self, tuple: &Tuple) -> bool {
        let object = side(&tuple.object_type, &tuple.object_id, &tuple.relation);
        let subject = side(
            &tuple.subject_type,
            &tuple.subject_id,
            &tuple.subject_relation,
        );
        let new = self
            .by_object
            .entry(object.clone())
            .or_default()
            .insert(subject.clone());
        if new {
            self.by_subject.entry(subject).or_default().insert(object);
        }
        new
    }

    /// Let `tuple` go; whether it was held.
    fn untuple(&mut self, tuple: &Tuple) -> bool {
        let object = side(&tuple.object_type, &tuple.object_id, &tuple.relation);
        let subject = side(
            &tuple.subject_type,
            &tuple.subject_id,
            &tuple.subject_relation,
        );
        let Some(subjects) = self.by_object.get_mut(&object) else {
            return false;
        };
        if !subjects.remove(&subject) {
            return false;
        }
        if subjects.is_empty() {
            self.by_object.remove(&object);
        }
        if let Some(objects) = self.by_subject.get_mut(&subject) {
            objects.remove(&object);
            if objects.is_empty() {
                self.by_subject.remove(&subject);
            }
        }
        true
    }
}

/// The name a field of a tuple holds: a text, or the variant of an enum whose
/// number it holds, by `names`, each number with its variant's name.
#[track_caller]
pub fn name_of(atom: &Atom, names: &[(i128, &str)]) -> String {
    match atom {
        Atom::Text(text) => text.clone(),
        Atom::Integer(number) => names
            .iter()
            .find(|(n, _)| n == number)
            .map(|(_, name)| String::from(*name))
            .unwrap_or_else(|| super::atom::unproven("a variant its enum declares")),
        _ => super::atom::unproven("a text or a value of an enum"),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        everyone, principal, viewer_of, PairChange, Principal, RelationRule, Relations, Rewrite,
        RewriteTerm, Tuple, ViewerKinds, ViewerOf,
    };
    use crate::view_maintenance::{Atom, KeptViewers, ViewWork};
    use alloc::string::String;
    use alloc::vec;
    use alloc::vec::Vec;

    /// docs/adr/0194, A2: a principal of one of several kinds is a viewer by its kind and
    /// its identity. Red if two principals of one identity are one viewer, if one of a
    /// kind the view does not name is a viewer, or if a view of one type is shown a
    /// principal of another.
    #[test]
    fn a_viewer_of_several_kinds_is_a_kind_and_an_identity() {
        const KINDS: ViewerKinds = ViewerKinds(&["license", "user"]);
        let of = |kind: &str, id| (String::from(kind), Atom::Integer(id));
        let seven = |kind: &str| KINDS.viewer(&of(kind, 7));
        let (license, user) = (seven("license"), seven("user"));
        assert!(license.is_some() && user.is_some() && license != user);
        assert_eq!(seven("person"), None);
        assert_eq!(KINDS.place("person"), None);
        let user = user.expect("a kind of the view");
        assert_eq!(
            Some(&user),
            KINDS
                .place("user")
                .map(|place| KINDS.atom(place, Atom::Integer(7)))
                .as_ref()
        );
        assert_eq!(principal(&KINDS, &user), of("user", 7));
        assert_eq!("user".viewer(&of("user", 7)), Some(Atom::Integer(7)));
        assert_eq!("user".viewer(&of("license", 7)), None);

        let mut kept = KeptViewers::new();
        kept.insert(user.clone());
        let change = |principal: Principal| PairChange {
            relation: 0,
            object: Atom::Integer(1),
            principal,
            holds: true,
        };
        assert_eq!(
            viewer_of(&change(of("user", 7)), &KINDS, &kept),
            Some((user, true))
        );
        assert_eq!(viewer_of(&change(of("license", 7)), &KINDS, &kept), None);
        assert_eq!(
            viewer_of(&change(everyone()), &KINDS, &kept),
            Some((Atom::Absent, true))
        );
    }

    /// The subjects of a relation's own tuples, no set of them and not everyone.
    const DIRECT: RewriteTerm = RewriteTerm::Direct {
        subjects: &[],
        everyone: false,
    };

    // The relations of the board of docs/adr/0151, D5, held to the reference
    // evaluator's test of the same rules (`sce-view-reference`, relations.rs):
    // groups nest, a project's viewers are its own, those of a group that views
    // it and those of its parent, less those it bans.
    const RULES: &[RelationRule] = &[
        RelationRule {
            object: "group",
            name: "member",
            rewrite: Rewrite {
                intersect: false,
                terms: &[RewriteTerm::Direct {
                    subjects: &[("group", "member")],
                    everyone: false,
                }],
                excluded: None,
            },
        },
        RelationRule {
            object: "project",
            name: "parent",
            rewrite: Rewrite {
                intersect: false,
                terms: &[DIRECT],
                excluded: None,
            },
        },
        RelationRule {
            object: "project",
            name: "banned",
            rewrite: Rewrite {
                intersect: false,
                terms: &[DIRECT],
                excluded: None,
            },
        },
        RelationRule {
            object: "project",
            name: "viewer",
            rewrite: Rewrite {
                intersect: false,
                terms: &[
                    RewriteTerm::Direct {
                        subjects: &[("group", "member")],
                        everyone: false,
                    },
                    RewriteTerm::Through {
                        relation: "parent",
                        then: "viewer",
                    },
                ],
                excluded: Some(&Rewrite {
                    intersect: false,
                    terms: &[RewriteTerm::Computed { relation: "banned" }],
                    excluded: None,
                }),
            },
        },
    ];

    const STRATA: &[&[usize]] = &[&[0, 1, 2], &[3]];

    const MEMBER: usize = 0;
    const VIEWER: usize = 3;

    fn tuple(object: (&str, i128), relation: &str, subject: (&str, i128), set: &str) -> Tuple {
        Tuple {
            object_type: String::from(object.0),
            object_id: Atom::Integer(object.1),
            relation: String::from(relation),
            subject_type: String::from(subject.0),
            subject_id: Atom::Integer(subject.1),
            subject_relation: String::from(set),
        }
    }

    fn person(id: i128) -> (String, Atom) {
        (String::from("person"), Atom::Integer(id))
    }

    fn board() -> Vec<Tuple> {
        vec![
            // Ann is in group 2, group 2 in group 1, and group 1 views project 10.
            tuple(("group", 2), "member", ("person", 7), ""),
            tuple(("group", 1), "member", ("group", 2), "member"),
            tuple(("project", 10), "viewer", ("group", 1), "member"),
            // Project 11's parent is 10; Ann is banned from 12, whose parent is 10.
            tuple(("project", 11), "parent", ("project", 10), ""),
            tuple(("project", 12), "parent", ("project", 10), ""),
            tuple(("project", 12), "banned", ("person", 7), ""),
        ]
    }

    #[test]
    fn nested_groups_a_parent_and_an_exclusion_are_derived() {
        let mut relations = Relations::new(RULES, STRATA);
        let mut work = ViewWork::default();
        relations.apply(&[], &board(), &mut work);
        for (project, stands) in [(10, true), (11, true), (12, false), (13, false)] {
            assert_eq!(
                relations.holds(VIEWER, &Atom::Integer(project), &person(7)),
                stands,
                "project {project}"
            );
        }
    }

    /// `product#open` admits everyone and `product#owner` does not; an asset is read by
    /// whom its product is open to, its owner, or a member of a group. The same rules
    /// and tuples as the reference evaluator's test (`sce-view-reference`,
    /// relations.rs), changed as they stand.
    #[test]
    fn everyone_is_carried_by_the_rules_and_only_from_where_it_is_admitted() {
        const OPEN: &[RewriteTerm] = &[RewriteTerm::Direct {
            subjects: &[],
            everyone: true,
        }];
        const fn union(terms: &'static [RewriteTerm]) -> Rewrite {
            Rewrite {
                intersect: false,
                terms,
                excluded: None,
            }
        }
        const RULES: &[RelationRule] = &[
            RelationRule {
                object: "group",
                name: "member",
                rewrite: union(OPEN),
            },
            RelationRule {
                object: "product",
                name: "open",
                rewrite: union(OPEN),
            },
            RelationRule {
                object: "product",
                name: "owner",
                rewrite: union(&[DIRECT]),
            },
            RelationRule {
                object: "asset",
                name: "product",
                rewrite: union(&[DIRECT]),
            },
            RelationRule {
                object: "asset",
                name: "reader",
                rewrite: union(&[
                    RewriteTerm::Direct {
                        subjects: &[("group", "member")],
                        everyone: false,
                    },
                    RewriteTerm::Through {
                        relation: "product",
                        then: "open",
                    },
                    RewriteTerm::Through {
                        relation: "product",
                        then: "owner",
                    },
                ]),
            },
        ];
        const READER: usize = 4;
        let mut relations = Relations::new(RULES, &[&[0, 1, 2, 3, 4]]);
        let mut work = ViewWork::default();
        let open = tuple(("product", 5), "open", ("everyone", 0), "");
        let tuples = [
            open.clone(),
            tuple(("product", 6), "owner", ("everyone", 0), ""),
            tuple(("product", 7), "open", ("everyone", 3), ""),
            tuple(("asset", 1), "product", ("product", 5), ""),
            tuple(("asset", 2), "product", ("product", 6), ""),
            tuple(("asset", 3), "product", ("product", 7), ""),
            tuple(("asset", 4), "reader", ("person", 7), ""),
            tuple(("asset", 5), "reader", ("everyone", 0), ""),
            tuple(("group", 1), "member", ("everyone", 0), ""),
            tuple(("asset", 6), "reader", ("group", 1), "member"),
        ];
        relations.apply(&[], &tuples, &mut work);
        let readers = |relations: &Relations, principal: &Principal| -> Vec<i128> {
            (1..=6)
                .filter(|asset| relations.holds(READER, &Atom::Integer(*asset), principal))
                .collect()
        };
        assert_eq!(readers(&relations, &everyone()), [1, 6]);
        assert_eq!(
            readers(&relations, &person(7)),
            [4],
            "a fact of its own alone"
        );
        // A viewer's objects are its own and everyone's.
        assert_eq!(
            relations.objects(READER, &person(7), &mut work),
            [4, 1, 6].map(Atom::Integer)
        );
        // Person 7 is made a reader of asset 1 itself, then the product closes:
        // of the viewers kept, 7 still stands there and 8 does not.
        let own = tuple(("asset", 1), "reader", ("person", 7), "");
        let mut kept = KeptViewers::new();
        for viewer in [7, 8] {
            kept.insert(Atom::Integer(viewer));
        }
        let changes = relations.apply(&[], core::slice::from_ref(&own), &mut work);
        assert_eq!(changes.len(), 1, "{changes:?}");
        assert_eq!(
            relations.standing(&changes[0], "person", &kept, &mut work),
            [(Atom::Integer(7), true)]
        );
        let changes = relations.apply(&[open], &[], &mut work);
        let closed = changes
            .iter()
            .find(|change| change.relation == READER)
            .expect("the asset is no longer everyone's");
        assert_eq!(
            relations.standing(closed, "person", &kept, &mut work),
            [(Atom::Integer(7), true), (Atom::Integer(8), false)]
        );
        // And everyone's fact outlives the viewer's own.
        assert_eq!(
            relations.standing(
                &PairChange {
                    relation: READER,
                    object: Atom::Integer(6),
                    principal: person(8),
                    holds: false,
                },
                "person",
                &kept,
                &mut work
            ),
            [(Atom::Integer(8), true)]
        );
        assert_eq!(readers(&relations, &everyone()), [6]);
        assert!(changes.contains(&PairChange {
            relation: READER,
            object: Atom::Integer(1),
            principal: everyone(),
            holds: false,
        }));
    }

    #[test]
    fn a_deleted_membership_takes_out_what_it_derived_and_keeps_what_another_derives() {
        let mut relations = Relations::new(RULES, STRATA);
        let mut work = ViewWork::default();
        let mut tuples = board();
        // A second way to project 10: Ann is a direct viewer of it as well.
        tuples.push(tuple(("project", 10), "viewer", ("person", 7), ""));
        relations.apply(&[], &tuples, &mut work);
        let nested = tuple(("group", 1), "member", ("group", 2), "member");
        let changes = relations.apply(core::slice::from_ref(&nested), &[], &mut work);
        // Ann leaves group 1; she still views 10 and 11 directly and by parent.
        assert!(changes.contains(&PairChange {
            relation: MEMBER,
            object: Atom::Integer(1),
            principal: person(7),
            holds: false,
        }));
        assert!(relations.holds(VIEWER, &Atom::Integer(10), &person(7)));
        assert!(relations.holds(VIEWER, &Atom::Integer(11), &person(7)));
        assert!(!changes.iter().any(|change| change.relation == VIEWER));
        // The direct tuple goes too: now nothing derives 10 or 11.
        let direct = tuple(("project", 10), "viewer", ("person", 7), "");
        let changes = relations.apply(&[direct], &[], &mut work);
        assert!(!relations.holds(VIEWER, &Atom::Integer(10), &person(7)));
        assert!(!relations.holds(VIEWER, &Atom::Integer(11), &person(7)));
        assert_eq!(
            changes
                .iter()
                .filter(|change| change.relation == VIEWER && !change.holds)
                .count(),
            2
        );
        // It comes back with the nested group, and both are derived again.
        relations.apply(&[], &[nested], &mut work);
        assert!(relations.holds(VIEWER, &Atom::Integer(11), &person(7)));
    }

    #[test]
    fn a_cycle_of_groups_does_not_hold_up_what_nothing_derives() {
        let mut relations = Relations::new(RULES, STRATA);
        let mut work = ViewWork::default();
        let tuples = vec![
            tuple(("group", 1), "member", ("person", 7), ""),
            tuple(("group", 2), "member", ("group", 1), "member"),
            tuple(("group", 1), "member", ("group", 2), "member"),
        ];
        relations.apply(&[], &tuples, &mut work);
        assert!(relations.holds(MEMBER, &Atom::Integer(2), &person(7)));
        // Ann's own membership goes: each group would hold her up through the
        // other, and the least fixed point holds her in neither.
        relations.apply(&[tuples[0].clone()], &[], &mut work);
        assert!(!relations.holds(MEMBER, &Atom::Integer(1), &person(7)));
        assert!(!relations.holds(MEMBER, &Atom::Integer(2), &person(7)));
    }

    #[test]
    fn a_ban_added_and_taken_away_moves_the_viewer_of_the_lower_stratum() {
        let mut relations = Relations::new(RULES, STRATA);
        let mut work = ViewWork::default();
        relations.apply(&[], &board(), &mut work);
        let ban = tuple(("project", 11), "banned", ("person", 7), "");
        let changes = relations.apply(&[], core::slice::from_ref(&ban), &mut work);
        assert!(!relations.holds(VIEWER, &Atom::Integer(11), &person(7)));
        assert!(changes.contains(&PairChange {
            relation: VIEWER,
            object: Atom::Integer(11),
            principal: person(7),
            holds: false,
        }));
        relations.apply(&[ban], &[], &mut work);
        assert!(relations.holds(VIEWER, &Atom::Integer(11), &person(7)));
    }

    #[test]
    fn a_deleted_membership_reads_nothing_of_an_unrelated_tree() {
        let deleted = tuple(("group", 2), "member", ("person", 7), "");
        let cost = |extra: i128| {
            let mut relations = Relations::new(RULES, STRATA);
            let mut work = ViewWork::default();
            let mut tuples = board();
            // A tree of groups no tuple of the board names, each the member of
            // the one before it, with a person in each.
            for g in 0..extra {
                tuples.push(tuple(
                    ("group", 1000 + g),
                    "member",
                    ("person", 9000 + g),
                    "",
                ));
                if g > 0 {
                    tuples.push(tuple(
                        ("group", 1000 + g - 1),
                        "member",
                        ("group", 1000 + g),
                        "member",
                    ));
                }
            }
            relations.apply(&[], &tuples, &mut work);
            let before = work;
            relations.apply(core::slice::from_ref(&deleted), &[], &mut work);
            work.since(before)
        };
        assert_eq!(cost(0), cost(200));
    }
}
