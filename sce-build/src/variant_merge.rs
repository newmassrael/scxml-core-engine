// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One source for every build of a product line, merged from the source each
//! distinct variant generates (ADR 0057 §9 and §10).
//!
//! The variants of a document are a choice between their sources, `⟨v₁, …, vₙ⟩`
//! in the choice calculus (Erwig and Walkingshaw, "The Choice Calculus: A
//! Representation for Software Variation", TOSEM 2011), and the source for
//! every build is that choice with every part the variants share factored out
//! of it, so that what is left of the choice stands at the smallest places
//! where the variants differ. The factoring is a semistructured merge (Apel et
//! al., "Semistructured Merge: Rethinking Merge in Revision Control Systems",
//! ESEC/FSE 2011): each list of a source a selector may stand in is aligned
//! member by member across the variants, a member they all write alike is
//! written once, a member some write is written under the selector of those
//! that write it, and members that differ only inside one list they share are
//! merged inside it. Where nothing is shared the members are alternatives,
//! each under its own selector.
//!
//! This module is the part of the merge no language decides. What a language
//! decides is a [`Dialect`]: its reader says which lists a source holds and
//! which members a selector may stand before, and its writer spells a member
//! under a selector. A member that some variants write, in a position no
//! selector may take, cannot be selected, and the choice moves to the member
//! that holds it. What is written is the variants' own text: the merge cuts and
//! joins it at the members' bounds and the writer puts each selector at its
//! member, so every comment a generated file carries, its `SCE-MAP` markers
//! among them, stays where the variant wrote it.
//!
//! Where the versions of a member are one term but for numbers the dialect's
//! reader marks, the choice is pushed down to the numbers (docs/adr/0234): the
//! member is written once, and each number that differs as one expression over
//! the builds, the Möbius expansion of its values over the order of the
//! variants by what they hold (Rota, "On the Foundations of Combinatorial
//! Theory I: Theory of Möbius Functions", 1964), each term under the selector
//! of the variants at or above its own ([`merge_folding`]).
//!
//! The merge is not argued correct here; the generation checks it build by
//! build against each variant ([`crate::variant_lift::Variants::first_mismatch`]).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;

use crate::variant_dialect::Dialect;

/// The variants a version of a source stands for.
pub type VariantSet = BTreeSet<usize>;

/// The predicate, as the dialect spells it, that holds in the builds of the
/// first set of variants, as an output read only in the builds of the second
/// asks it.
pub type Spell<'s> = dyn Fn(&VariantSet, &VariantSet) -> String + 's;

/// Whether every condition that holds in the builds of the first variant holds
/// in those of the second: the order of the variants by what they hold, over
/// which [`merge_folding`] expands a number that differs across them. It is a
/// partial order: reflexive, and two variants each below the other are one.
pub type Below<'b> = dyn Fn(usize, usize) -> bool + 'b;

/// Why sources could not be merged: a generator defect, or a difference that
/// stands where no selector may.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmerged(pub String);

/// `sources`, each the text one set of variants generates in `dialect`,
/// merged into one text whose every member stands under the selector `spell`
/// gives for the variants that write it.
pub fn merge<D: Dialect + ?Sized>(
    sources: &[(VariantSet, &str)],
    dialect: &D,
    spell: &Spell<'_>,
) -> Result<String, Unmerged> {
    merge_with(sources, dialect, spell, None)
}

/// [`merge`], and members the versions write alike but for the numbers the
/// dialect's reader marks are written once (docs/adr/0234): each number in
/// which they differ is written by the dialect ([`Dialect::number`]) as one
/// expression whose value in each build is the number that build's variant
/// writes. `below` orders the variants by what they hold.
///
/// The value is the Möbius expansion of the numbers over that order: `d(w)`,
/// the number of `w` less the terms of every variant below it, is added in the
/// builds of the variants at or above `w`. The order's zeta matrix is
/// unitriangular, so the expansion exists, is integral and is unique whatever
/// the numbers are. For a dense number, a base and the slots each gated
/// element before it occupies, the terms are that base and, for each condition
/// before it, the slots its elements occupy.
pub fn merge_folding<D: Dialect + ?Sized>(
    sources: &[(VariantSet, &str)],
    dialect: &D,
    spell: &Spell<'_>,
    below: &Below<'_>,
) -> Result<String, Unmerged> {
    merge_with(sources, dialect, spell, Some(below))
}

fn merge_with<D: Dialect + ?Sized>(
    sources: &[(VariantSet, &str)],
    dialect: &D,
    spell: &Spell<'_>,
    below: Option<&Below<'_>>,
) -> Result<String, Unmerged> {
    // Variants that wrote the same text are one version.
    let mut versions: Vec<(VariantSet, &str)> = Vec::new();
    for (set, text) in sources {
        match versions.iter_mut().find(|(_, written)| written == text) {
            Some((holding, _)) => holding.extend(set.iter().copied()),
            None => versions.push((set.clone(), text)),
        }
    }
    if let [(_, text)] = versions.as_slice() {
        return Ok(text.to_string());
    }
    let mut trees = Interner::default();
    let read: Vec<Source> = versions
        .iter()
        .map(|(_, text)| dialect.read(text, &mut trees))
        .collect::<Result<_, _>>()?;
    let top: Vec<Version> = versions
        .iter()
        .zip(&read)
        .map(|((set, _), source)| Version {
            set: set.clone(),
            source,
            list: &source.lists[&source.top],
        })
        .collect();
    Merge {
        dialect,
        spell,
        below,
    }
    .list(&top)
}

/// The identity of a token tree among all the sources one merge reads: two
/// trees have one id exactly when they are the same tokens, so the merge
/// compares members and the groups inside them by id (hash-consing).
pub type TreeId = u32;

/// The ids of the token trees of the sources one merge reads.
#[derive(Debug, Default)]
pub struct Interner {
    ids: HashMap<Shape, TreeId>,
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum Shape {
    Token(String),
    Group(char, Vec<TreeId>),
    Run(Vec<TreeId>),
    /// Any number a fold may write, by the suffix it is written with: the
    /// hole of a skeleton.
    Number(String),
}

impl Interner {
    fn intern(&mut self, shape: Shape) -> TreeId {
        let next = TreeId::try_from(self.ids.len()).expect("fewer token trees than ids");
        *self.ids.entry(shape).or_insert(next)
    }

    /// A token, by a spelling the dialect gives each token that two tokens
    /// share exactly when they are the same token.
    pub fn token(&mut self, spelling: String) -> Tree {
        let id = self.intern(Shape::Token(spelling));
        Tree {
            id,
            skeleton: id,
            group: None,
            number: None,
        }
    }

    /// A number a fold may write as one expression over the builds
    /// (docs/adr/0234): an integer `value` spelled `spelling`, its decimal
    /// digits and then `suffix`, at `range` of its source, standing where the
    /// dialect's language takes any expression of its type with no
    /// parentheses. It is the token `spelling` as any other is, and its
    /// skeleton is the hole of its suffix.
    pub fn number(
        &mut self,
        spelling: String,
        value: u128,
        suffix: String,
        range: Range<usize>,
    ) -> Tree {
        let id = self.intern(Shape::Token(spelling));
        let skeleton = self.intern(Shape::Number(suffix.clone()));
        Tree {
            id,
            skeleton,
            group: None,
            number: Some(Number {
                value,
                suffix,
                range,
            }),
        }
    }

    /// The tokens `trees` between the delimiter `delimiter` and its match, the
    /// text between the two starting at the offset `content`.
    pub fn group(&mut self, delimiter: char, content: usize, trees: Vec<Tree>) -> Tree {
        let id = self.intern(Shape::Group(
            delimiter,
            trees.iter().map(|tree| tree.id).collect(),
        ));
        let skeleton = self.intern(Shape::Group(
            delimiter,
            trees.iter().map(|tree| tree.skeleton).collect(),
        ));
        Tree {
            id,
            skeleton,
            number: None,
            group: Some(Group {
                delimiter,
                content,
                trees,
            }),
        }
    }

    /// The member of a list whose text is `range` and whose tokens are
    /// `trees`; `selectable` says whether a selector may stand at it.
    pub fn member(&mut self, range: Range<usize>, trees: Vec<Tree>, selectable: bool) -> Member {
        let key = self.intern(Shape::Run(trees.iter().map(|tree| tree.id).collect()));
        let skeleton = self.intern(Shape::Run(trees.iter().map(|tree| tree.skeleton).collect()));
        Member {
            range,
            trees,
            key,
            skeleton,
            selectable,
        }
    }
}

/// A token, or tokens between a delimiter and its match.
#[derive(Debug, Clone)]
pub struct Tree {
    id: TreeId,
    /// The id of the tree with every number a fold may write made the hole of
    /// its suffix: two trees have one skeleton exactly when they are the same
    /// tokens but for such numbers. The tree's id where it holds none.
    skeleton: TreeId,
    group: Option<Group>,
    number: Option<Number>,
}

/// A number a fold may write ([`Interner::number`]).
#[derive(Debug, Clone)]
struct Number {
    value: u128,
    suffix: String,
    /// Its text in its source.
    range: Range<usize>,
}

#[derive(Debug, Clone)]
struct Group {
    delimiter: char,
    /// The offset the text between the delimiters starts at: where a list
    /// whose content it is is recorded in its source.
    content: usize,
    trees: Vec<Tree>,
}

/// A member of a list in one source.
#[derive(Debug)]
pub struct Member {
    /// Its text, from its first token to its last, the separator after it
    /// included.
    range: Range<usize>,
    trees: Vec<Tree>,
    /// The id of its tokens, which says whether two members are alike.
    key: TreeId,
    /// The id of its tokens with every number a fold may write made a hole
    /// ([`Tree`]'s skeleton): its key where it holds none.
    skeleton: TreeId,
    selectable: bool,
}

impl Member {
    /// The id of its tokens: two members of the sources of one merge have one
    /// key exactly when they are the same tokens.
    pub fn key(&self) -> TreeId {
        self.key
    }

    /// Its tokens, as the dialect read them.
    pub fn trees(&self) -> &[Tree] {
        &self.trees
    }
}

/// A list of one source a selector may stand in.
#[derive(Debug)]
pub struct List {
    /// What list of the language it is; the versions of one list are lists
    /// of one kind.
    pub kind: &'static str,
    /// Whether its members are separated by commas.
    pub separated: bool,
    /// Its text between its delimiters: all of the file for the top list.
    pub content: Range<usize>,
    pub members: Vec<Member>,
}

/// One source, read: its text, and every list in it by the offset its content
/// starts at.
#[derive(Debug)]
pub struct Source<'t> {
    pub text: &'t str,
    /// The offset of the list that holds the rest.
    pub top: usize,
    pub lists: BTreeMap<usize, List>,
}

/// One version of a list: the variants that write it alike, the source of one
/// of them, and the list in that source.
#[derive(Clone)]
struct Version<'v> {
    set: VariantSet,
    source: &'v Source<'v>,
    list: &'v List,
}

/// One position of the merged list: each distinct member written there, with
/// the variants that write it.
struct Slot {
    groups: Vec<Alike>,
}

/// A member several versions write alike.
struct Alike {
    set: VariantSet,
    /// The member in each version that writes it: (version, member).
    at: Vec<(usize, usize)>,
}

impl Slot {
    fn key(&self, versions: &[Version<'_>], group: usize) -> TreeId {
        let (version, member) = self.groups[group].at[0];
        versions[version].list.members[member].key
    }

    fn has_key(&self, versions: &[Version<'_>], key: TreeId) -> Option<usize> {
        (0..self.groups.len()).find(|&group| self.key(versions, group) == key)
    }
}

/// A merge in one dialect, under one spelling of the selectors.
struct Merge<'m, D: ?Sized> {
    dialect: &'m D,
    spell: &'m Spell<'m>,
    /// The order of the variants, when numbers are folded ([`merge_folding`]).
    below: Option<&'m Below<'m>>,
}

impl<D: Dialect + ?Sized> Merge<'_, D> {
    /// The merged content of the list `versions` are versions of.
    fn list(&self, versions: &[Version<'_>]) -> Result<String, Unmerged> {
        let list = versions[0].list;
        if versions
            .iter()
            .any(|version| version.list.kind != list.kind)
        {
            return Err(Unmerged(
                "the variants write different lists at one place".into(),
            ));
        }
        let within: VariantSet = versions
            .iter()
            .flat_map(|version| version.set.iter().copied())
            .collect();
        let slots = align(versions, self.below.is_some());
        // The version that stands for the most variants lends the text between
        // members: the layout and comments the most builds read.
        let lender = (0..versions.len())
            .max_by_key(|&version| versions[version].set.len())
            .expect("a list has a version");
        let mut out = String::new();
        let mut previous: Option<&Slot> = None;
        for slot in &slots {
            let (version, member) = lead_source(slot, previous);
            previous = Some(slot);
            let lead = lead_of(&versions[version], member);
            let indent = lead
                .rsplit('\n')
                .next()
                .filter(|last| lead.contains('\n') && last.chars().all(char::is_whitespace))
                .unwrap_or("");
            let written = self.slot(versions, slot, &within, indent)?;
            // Two members that each start their own version's list have no text
            // between them; they are put on lines of their own.
            if lead.is_empty() && out.chars().last().is_some_and(|c| !c.is_whitespace()) {
                out.push('\n');
            }
            out.push_str(lead);
            out.push_str(&written);
            if list.separated && !written.trim_end().ends_with(',') {
                out.push(',');
            }
        }
        let lent = &versions[lender];
        let tail_start = lent
            .list
            .members
            .last()
            .map_or(lent.list.content.start, |member| member.range.end);
        out.push_str(&lent.source.text[tail_start..lent.list.content.end]);
        Ok(out)
    }

    /// A slot, written: each of its members under its selector, each on a line
    /// of its own at `indent`, or the members merged inside the one list they
    /// differ in.
    fn slot(
        &self,
        versions: &[Version<'_>],
        slot: &Slot,
        within: &VariantSet,
        indent: &str,
    ) -> Result<String, Unmerged> {
        if let [group] = slot.groups.as_slice() {
            let text = member_text(versions, group.at[0]);
            return self.selected(versions, &group.set, within, group.at[0], text);
        }
        let union: VariantSet = slot
            .groups
            .iter()
            .flat_map(|group| group.set.iter().copied())
            .collect();
        let deeper = match self.inside(versions, slot) {
            Ok(merged) => {
                let lender = slot_lead_source(slot);
                return self.selected(versions, &union, within, lender, &merged);
            }
            Err(deeper) => deeper,
        };
        // The groups of a slot are written by disjoint sets of variants, so
        // none of two or more holds in every build of `within`.
        let alternatives = slot
            .groups
            .iter()
            .map(|group| {
                let (version, _) = group.at[0];
                self.refuse_unselectable(versions, group.at[0])?;
                let mut text = member_text(versions, group.at[0]).to_string();
                if versions[version].list.separated && !text.trim_end().ends_with(',') {
                    text.push(',');
                }
                Ok(((self.spell)(&group.set, within), text))
            })
            .collect::<Result<Vec<_>, Unmerged>>()
            // The members could not be selected whole because a list inside
            // them could not be merged: that list's refusal is the cause.
            .map_err(|whole| deeper.unwrap_or(whole))?;
        Ok(self.dialect.alternatives(&alternatives, indent))
    }

    /// `text`, the member `at` or what it is merged into, written for the
    /// builds of `set` within those of `within`.
    fn selected(
        &self,
        versions: &[Version<'_>],
        set: &VariantSet,
        within: &VariantSet,
        at: (usize, usize),
        text: &str,
    ) -> Result<String, Unmerged> {
        if set.is_superset(within) {
            return Ok(text.to_string());
        }
        self.refuse_unselectable(versions, at)?;
        Ok(self.dialect.select(&(self.spell)(set, within), text))
    }

    fn refuse_unselectable(
        &self,
        versions: &[Version<'_>],
        (version, member): (usize, usize),
    ) -> Result<(), Unmerged> {
        let version = &versions[version];
        let member = &version.list.members[member];
        if member.selectable {
            return Ok(());
        }
        Err(Unmerged(format!(
            "a member only some variants write stands where no selector may: {}",
            &version.source.text[member.range.clone()]
        )))
    }

    /// The slot's members written as one: alike but for numbers, each number
    /// they differ in folded ([`merge_folding`]); or merged inside the deepest
    /// list outside which they are alike but for numbers, written as the member
    /// that holds the most variants writes it with that list's content and
    /// those numbers replaced. The error is `None` when they differ outside
    /// every list, and otherwise the refusal of the deepest list they differ
    /// in.
    fn inside(&self, versions: &[Version<'_>], slot: &Slot) -> Result<String, Option<Unmerged>> {
        let members: Vec<(usize, &Member)> = slot
            .groups
            .iter()
            .map(|group| {
                let (version, member) = group.at[0];
                (version, &versions[version].list.members[member])
            })
            .collect();
        let lender = (0..members.len())
            .max_by_key(|&i| slot.groups[i].set.len())
            .expect("a slot has a group");
        let folding = self.below.is_some();
        // Each list the members share, outermost first, as the offset its
        // content starts at in each member's source, with how many of the
        // numbers they differ in stand outside it.
        let mut shared: Vec<(Vec<usize>, usize)> = Vec::new();
        // Each number the members differ in outside the deepest list so far, as
        // the tree that holds it in each member.
        let mut numbers: Vec<Vec<&Tree>> = Vec::new();
        let mut trees: Vec<&[Tree]> = members.iter().map(|(_, m)| m.trees.as_slice()).collect();
        while let Some(mut found) = differences(&trees, folding) {
            if folding {
                // A group alike but for numbers that holds a list the comments
                // name otherwise in two members is not folded by the place of
                // each tree: it differs as other tokens do, so the merge takes
                // it apart down to that list and aligns its members by their
                // comments (docs/adr/0234).
                let (alike, named_apart): (Vec<usize>, Vec<usize>) =
                    found.numbers.iter().partition(|&&at| {
                        trees
                            .iter()
                            .map(|run| run[at].group.as_ref())
                            .collect::<Option<Vec<&Group>>>()
                            .is_none_or(|groups| named_alike_within(versions, &members, &groups))
                    });
                found.numbers = alike;
                found.others.extend(named_apart);
                found.others.sort_unstable();
            }
            let here = found
                .numbers
                .iter()
                .map(|&at| trees.iter().map(|run| &run[at]).collect::<Vec<&Tree>>());
            let position = match found.others.as_slice() {
                [] if shared.is_empty() => {
                    // Alike but for numbers: the member is written once, where
                    // that is no longer than its versions under their
                    // selectors.
                    numbers.extend(here);
                    return self
                        .replaced(versions, slot, &members, lender, &numbers, None)
                        .filter(|folded| self.no_longer(versions, slot, &members, folded))
                        .ok_or(None);
                }
                [position] => *position,
                _ => break,
            };
            let Some(groups) = trees
                .iter()
                .map(|t| t[position].group.as_ref())
                .collect::<Option<Vec<&Group>>>()
            else {
                break;
            };
            if groups.iter().any(|g| g.delimiter != groups[0].delimiter) {
                break;
            }
            numbers.extend(here);
            shared.push((
                groups.iter().map(|group| group.content).collect(),
                numbers.len(),
            ));
            // A list whose members the comments name otherwise in two members
            // (a table whose rows are of other elements in two builds, the
            // same tokens but for numbers) is merged here, each member aligned
            // by its comments, and not taken apart further by the place of
            // each tree (docs/adr/0234).
            if folding && !named_alike(versions, &members, &groups) {
                break;
            }
            trees = groups.iter().map(|group| group.trees.as_slice()).collect();
        }
        let mut deepest = None;
        for (offsets, outside) in shared.iter().rev() {
            let lists: Option<Vec<&List>> = offsets
                .iter()
                .zip(&members)
                .map(|(offset, (version, _))| versions[*version].source.lists.get(offset))
                .collect();
            let Some(lists) = lists else {
                continue;
            };
            let inner: Vec<Version> = slot
                .groups
                .iter()
                .zip(&lists)
                .zip(&members)
                .map(|((group, list), (version, _))| Version {
                    set: group.set.clone(),
                    source: versions[*version].source,
                    list,
                })
                .collect();
            let content = match self.list(&inner) {
                Ok(content) => content,
                Err(refused) => {
                    deepest.get_or_insert(refused);
                    continue;
                }
            };
            let list = (lists[lender].content.clone(), content);
            if let Some(written) = self.replaced(
                versions,
                slot,
                &members,
                lender,
                &numbers[..*outside],
                Some(list),
            ) {
                return Ok(written);
            }
        }
        Err(deepest)
    }

    /// Whether `folded`, the slot's members written once, is no longer than
    /// the alternatives it stands for: each version of the member under the
    /// selector of the variants that write it, as [`Merge::list`] writes them.
    /// A number folded over variants that do not add to it one element each
    /// (rows a comment does not tell apart, aligned by their place) is a sum
    /// of many terms, which the alternatives are shorter than.
    fn no_longer(
        &self,
        versions: &[Version<'_>],
        slot: &Slot,
        members: &[(usize, &Member)],
        folded: &str,
    ) -> bool {
        let within: VariantSet = versions
            .iter()
            .flat_map(|version| version.set.iter().copied())
            .collect();
        let written = |set: &VariantSet, text: &str| {
            if set.is_superset(&within) {
                text.len()
            } else {
                self.dialect.select(&(self.spell)(set, &within), text).len()
            }
        };
        let held: VariantSet = slot
            .groups
            .iter()
            .flat_map(|group| group.set.iter().copied())
            .collect();
        let alternatives: usize = slot
            .groups
            .iter()
            .zip(members)
            .map(|(group, (version, member))| {
                written(
                    &group.set,
                    &versions[*version].source.text[member.range.clone()],
                )
            })
            .sum();
        written(&held, folded) <= alternatives
    }

    /// The member `members[lender]`, its text with the content of a list
    /// replaced by what `list` writes there and each number of `numbers` (the
    /// tree that holds it in each member) by one expression over the builds.
    /// `None` when a number cannot be written so.
    fn replaced(
        &self,
        versions: &[Version<'_>],
        slot: &Slot,
        members: &[(usize, &Member)],
        lender: usize,
        numbers: &[Vec<&Tree>],
        list: Option<(Range<usize>, String)>,
    ) -> Option<String> {
        let sets: Vec<&VariantSet> = slot.groups.iter().map(|group| &group.set).collect();
        let (version, member) = members[lender];
        let mut replacements: Vec<(Range<usize>, String)> = list.into_iter().collect();
        for number in numbers {
            self.fold(
                number,
                &sets,
                (lender, member.range.start),
                &mut replacements,
            )?;
        }
        replacements.sort_by_key(|(range, _)| range.start);
        let text = versions[version].source.text;
        let mut out = String::new();
        let mut at = member.range.start;
        for (range, written) in replacements {
            out.push_str(&text[at..range.start]);
            out.push_str(&written);
            at = range.end;
        }
        out.push_str(&text[at..member.range.end]);
        Some(out)
    }

    /// Each number in which `trees`, one tree of each member written by the
    /// variants of `sets` and alike but for numbers, differ, written into
    /// `out` at its place in the tree of the member `lender.0`, whose text
    /// starts at `lender.1`, as one expression whose value in each build is
    /// the number that build's variant writes.
    fn fold(
        &self,
        trees: &[&Tree],
        sets: &[&VariantSet],
        lender: (usize, usize),
        out: &mut Vec<(Range<usize>, String)>,
    ) -> Option<()> {
        if trees.iter().all(|tree| tree.id == trees[0].id) {
            return Some(());
        }
        let (index, start) = lender;
        if let Some(number) = &trees[index].number {
            let mut values: BTreeMap<usize, u128> = BTreeMap::new();
            for (tree, set) in trees.iter().zip(sets) {
                let value = tree.number.as_ref()?.value;
                values.extend(set.iter().map(|&variant| (variant, value)));
            }
            let leads = number.range.start == start;
            out.push((
                number.range.clone(),
                self.expression(&values, &number.suffix, leads)?,
            ));
            return Some(());
        }
        let groups: Vec<&Group> = trees
            .iter()
            .map(|tree| tree.group.as_ref())
            .collect::<Option<_>>()?;
        for at in 0..groups[0].trees.len() {
            let inner: Vec<&Tree> = groups
                .iter()
                .map(|group| group.trees.get(at))
                .collect::<Option<_>>()?;
            self.fold(&inner, sets, lender, out)?;
        }
        Some(())
    }

    /// The number each variant of `values` writes, as one expression of the
    /// dialect over the builds of those variants: the Möbius expansion of the
    /// numbers over the order `below` gives them ([`merge_folding`]), the
    /// term of a variant every one of them is above in the constant, and each
    /// other term under the selector of the variants at or above its own.
    /// `leads` says the number begins its member ([`Dialect::number`]).
    fn expression(
        &self,
        values: &BTreeMap<usize, u128>,
        suffix: &str,
        leads: bool,
    ) -> Option<String> {
        let below = self.below?;
        let within: VariantSet = values.keys().copied().collect();
        // A variant after every variant below it: one strictly below another
        // has fewer variants below it.
        let mut order: Vec<usize> = within.iter().copied().collect();
        order.sort_by_key(|&w| within.iter().filter(|&&v| below(v, w)).count());
        let mut terms: BTreeMap<usize, i128> = BTreeMap::new();
        for &w in &order {
            let lower: i128 = terms
                .iter()
                .filter(|(v, _)| below(**v, w))
                .map(|(_, term)| *term)
                .sum();
            terms.insert(w, i128::try_from(values[&w]).ok()? - lower);
        }
        let mut constant: i128 = 0;
        let mut written: Vec<(String, i128)> = Vec::new();
        for &v in &order {
            let term = terms[&v];
            if term == 0 {
                continue;
            }
            let above: VariantSet = within.iter().copied().filter(|&w| below(v, w)).collect();
            if above == within {
                constant += term;
            } else {
                written.push(((self.spell)(&above, &within), term));
            }
        }
        self.dialect
            .number(u128::try_from(constant).ok()?, suffix, &written, leads)
    }
}

/// Where runs of trees differ: the positions at which they differ only in
/// numbers a fold may write, which are found only when `folding`, and the
/// rest.
#[derive(Default)]
struct Differences {
    numbers: Vec<usize>,
    others: Vec<usize>,
}

/// The positions at which runs of trees of one length differ, or `None` when
/// they differ in length.
fn differences(runs: &[&[Tree]], folding: bool) -> Option<Differences> {
    let length = runs[0].len();
    if runs.iter().any(|run| run.len() != length) {
        return None;
    }
    let mut found = Differences::default();
    for at in 0..length {
        if runs.iter().all(|run| run[at].id == runs[0][at].id) {
            continue;
        }
        if folding
            && runs
                .iter()
                .all(|run| run[at].skeleton == runs[0][at].skeleton)
        {
            found.numbers.push(at);
        } else {
            found.others.push(at);
        }
    }
    Some(found)
}

/// The member whose leading text a slot is written after: that of the group
/// that stands for the most variants.
fn slot_lead_source(slot: &Slot) -> (usize, usize) {
    let group = slot
        .groups
        .iter()
        .max_by_key(|group| group.set.len())
        .expect("a slot has a group");
    group.at[0]
}

/// The member whose leading text a slot is written after, `previous` the slot
/// written before it: one that follows a member of `previous` in its own
/// version, or starts its version's list where `previous` is none, so that the
/// text between the two is a version's own; of those, the one that stands for
/// the most variants. A slot no member of which so follows is led as the
/// slot's members are ([`slot_lead_source`]).
///
/// Leading text a version writes before a member that is first only in it (a
/// comment over a run of members, say) is then written once, before the slot
/// it leads in that version, and not again before the next.
fn lead_source(slot: &Slot, previous: Option<&Slot>) -> (usize, usize) {
    let follows = |&(version, member): &(usize, usize)| match previous {
        None => member == 0,
        Some(previous) => {
            member > 0
                && previous
                    .groups
                    .iter()
                    .any(|group| group.at.contains(&(version, member - 1)))
        }
    };
    slot.groups
        .iter()
        .filter_map(|group| {
            let at = group.at.iter().find(|&at| follows(at))?;
            Some((group.set.len(), *at))
        })
        .max_by_key(|(variants, _)| *variants)
        .map_or_else(|| slot_lead_source(slot), |(_, at)| at)
}

/// The text between a member and the one before it in its list.
fn lead_of<'v>(version: &Version<'v>, member: usize) -> &'v str {
    let members = &version.list.members;
    let start = if member == 0 {
        version.list.content.start
    } else {
        members[member - 1].range.end
    };
    &version.source.text[start..members[member].range.start]
}

fn member_text<'v>(versions: &[Version<'v>], (version, member): (usize, usize)) -> &'v str {
    let version = &versions[version];
    &version.source.text[version.list.members[member].range.clone()]
}

/// The positions of the merged list: the versions' members aligned, each
/// version in turn against those before it. Members alike are aligned by the
/// longest common subsequence of their keys; between two aligned members, a
/// member of the new version is put beside one it differs from only inside a
/// list they share, which the write merges inside it, or, when `folding`, only
/// in numbers, or in both, and the rest are positions of their own. The order
/// of every version is kept: two members of one version are in its order, and
/// two that no version writes together are in no build together, so either
/// order is the order of every build.
///
/// When `folding`, members alike but for numbers are aligned as members alike
/// are, where the text that leads them is the same ([`Label`]): a member that
/// holds numbers is one element of the machine, the row of a dense table, say,
/// which the comment over it names by what no build changes (docs/adr/0234),
/// and two rows with the same tokens that the comments say are of two elements
/// are not aligned. A member that holds no number is aligned by its tokens
/// alone.
///
/// When `folding`, the versions are aligned in the order [`star_order`] gives:
/// the version most alike to all others first, whose members every later one
/// is aligned with.
fn align(versions: &[Version<'_>], folding: bool) -> Vec<Slot> {
    let labels: Option<Vec<Vec<Label>>> = folding.then(|| versions.iter().map(labels).collect());
    let order: Vec<usize> = match &labels {
        Some(labels) => star_order(versions, labels),
        None => (0..versions.len()).collect(),
    };
    let first = order[0];
    let mut slots: Vec<Slot> = (0..versions[first].list.members.len())
        .map(|member| Slot {
            groups: vec![Alike {
                set: versions[first].set.clone(),
                at: vec![(first, member)],
            }],
        })
        .collect();
    for &version in &order[1..] {
        let members = &versions[version].list.members;
        let pairs = longest_common(slots.len(), members.len(), |s, m| {
            takes(versions, labels.as_deref(), &slots[s], (version, m))
        });
        let mut next: Vec<Slot> = Vec::new();
        let (mut s, mut m) = (0, 0);
        let mut taken: Vec<Option<Slot>> = slots.into_iter().map(Some).collect();
        for &(ps, pm) in pairs
            .iter()
            .chain(std::iter::once(&(taken.len(), members.len())))
        {
            // The gap before this pair: unmatched slots s..ps, members m..pm.
            let gap_slots: Vec<Slot> = (s..ps).map(|i| taken[i].take().expect("a slot")).collect();
            next.extend(place_gap(
                versions,
                version,
                gap_slots,
                m..pm,
                labels.as_deref(),
            ));
            if ps < taken.len() {
                let mut slot = taken[ps].take().expect("a slot");
                match same_group(versions, labels.as_deref(), &slot, (version, pm)) {
                    Some(group) => {
                        slot.groups[group]
                            .set
                            .extend(versions[version].set.iter().copied());
                        slot.groups[group].at.push((version, pm));
                    }
                    // Alike but for numbers: a version of its own there.
                    None => slot.groups.push(Alike {
                        set: versions[version].set.clone(),
                        at: vec![(version, pm)],
                    }),
                }
                next.push(slot);
            }
            s = ps + 1;
            m = pm + 1;
        }
        slots = next;
    }
    slots
}

/// The order versions are aligned in: the centre of a star alignment
/// (Gusfield 1993), the version whose members align with the most members of
/// all the others, then the others, each in turn the most alike to the centre
/// of those left, ties in the versions' order. Each later version is aligned
/// with the slots the centre lays out, which in a product line is the build
/// that holds the most elements in the document's order: a member a smaller
/// build writes is aligned with the centre's, and not with one an earlier
/// smaller build happened to place, which another build writes in the other
/// order (docs/adr/0234).
fn star_order(versions: &[Version<'_>], labels: &[Vec<Label>]) -> Vec<usize> {
    let count = versions.len();
    let mut alike = vec![vec![0usize; count]; count];
    let pairs = (0..count).flat_map(|one| (one + 1..count).map(move |other| (one, other)));
    for (one, other) in pairs {
        let aligned = longest_common(
            versions[one].list.members.len(),
            versions[other].list.members.len(),
            |a, b| members_alike(versions, labels, (one, a), (other, b)),
        )
        .len();
        alike[one][other] = aligned;
        alike[other][one] = aligned;
    }
    let centre = (0..count)
        .max_by_key(|&version| {
            (
                alike[version].iter().sum::<usize>(),
                std::cmp::Reverse(version),
            )
        })
        .unwrap_or(0);
    let mut rest: Vec<usize> = (0..count).filter(|&version| version != centre).collect();
    rest.sort_by_key(|&version| std::cmp::Reverse(alike[centre][version]));
    std::iter::once(centre).chain(rest).collect()
}

/// Whether two members, each of a version, by (version, member), are aligned:
/// the same tokens but for numbers and, if they hold a number, led by the same
/// text ([`Label`]).
fn members_alike(
    versions: &[Version<'_>],
    labels: &[Vec<Label>],
    (one, a): (usize, usize),
    (other, b): (usize, usize),
) -> bool {
    let ours = &versions[one].list.members[a];
    let theirs = &versions[other].list.members[b];
    ours.skeleton == theirs.skeleton
        && (ours.key == ours.skeleton || labels[one][a].lead == labels[other][b].lead)
}

/// Whether the member `member` of a version is aligned with a slot: it is
/// the same tokens as one of the slot's members or, with `labels` (each
/// member's [`Label`], by version), the same tokens but for numbers and, if
/// it holds a number, led by the same text.
fn takes(
    versions: &[Version<'_>],
    labels: Option<&[Vec<Label>]>,
    slot: &Slot,
    (version, member): (usize, usize),
) -> bool {
    let theirs = &versions[version].list.members[member];
    let Some(labels) = labels else {
        return slot.has_key(versions, theirs.key).is_some();
    };
    slot.groups
        .iter()
        .any(|group| members_alike(versions, labels, group.at[0], (version, member)))
}

/// The group of a slot the member `member` of a version is written by: one
/// whose member is the same tokens and, with `labels`, where they hold a
/// number, the same comments too. Members that are the same
/// tokens but whose comments name other elements (a table whose rows are of
/// other states in two builds, say) are two groups, so that the merge inside
/// them aligns each by its own comments.
fn same_group(
    versions: &[Version<'_>],
    labels: Option<&[Vec<Label>]>,
    slot: &Slot,
    (version, member): (usize, usize),
) -> Option<usize> {
    let theirs = &versions[version].list.members[member];
    (0..slot.groups.len()).find(|&group| {
        let (at, index) = slot.groups[group].at[0];
        let ours = &versions[at].list.members[index];
        ours.key == theirs.key
            && labels.is_none_or(|labels| {
                ours.key == ours.skeleton
                    || labels[at][index].whole == labels[version][member].whole
            })
    })
}

/// What a member's comments say: its text with its whitespace made one space.
/// The comments a machine's tables are printed with name each row and entry
/// by what no build of a product line changes (docs/adr/0234), so they are
/// compared as written.
struct Label {
    /// The text that leads it, from the end of the member before it (or the
    /// start of the list) to its first token.
    lead: String,
    /// That text and its own.
    whole: String,
}

/// The [`Label`] of each member of a version's list.
fn labels(version: &Version<'_>) -> Vec<Label> {
    labels_of(version.source.text, version.list)
}

/// The [`Label`] of each member of `list`, a list of the source `text`.
fn labels_of(text: &str, list: &List) -> Vec<Label> {
    let mut start = list.content.start;
    list.members
        .iter()
        .map(|member| {
            let label = Label {
                lead: spaced(&text[start..member.range.start]),
                whole: spaced(&text[start..member.range.end]),
            };
            start = member.range.end;
            label
        })
        .collect()
}

/// Whether the lists `groups` delimit, one in each of `members`, name their
/// members alike: each list's members led by the same text, in order. A list
/// a source does not hold as a list is named by its tokens alone.
fn named_alike(versions: &[Version<'_>], members: &[(usize, &Member)], groups: &[&Group]) -> bool {
    let leads = |(version, _): &(usize, &Member), group: &&Group| {
        let source = versions[*version].source;
        source.lists.get(&group.content).map(|list| {
            labels_of(source.text, list)
                .into_iter()
                .map(|label| label.lead)
                .collect::<Vec<String>>()
        })
    };
    let mut named = members
        .iter()
        .zip(groups)
        .map(|(member, group)| leads(member, group));
    let Some(first) = named.next() else {
        return true;
    };
    named.all(|other| match (&first, &other) {
        (Some(first), Some(other)) => first == other,
        _ => true,
    })
}

/// Whether the lists `groups` delimit, and every list inside them where they
/// differ, name their members alike ([`named_alike`]).
fn named_alike_within(
    versions: &[Version<'_>],
    members: &[(usize, &Member)],
    groups: &[&Group],
) -> bool {
    if !named_alike(versions, members, groups) {
        return false;
    }
    let length = groups[0].trees.len();
    if groups.iter().any(|group| group.trees.len() != length) {
        return true;
    }
    (0..length).all(|at| {
        let trees: Vec<&Tree> = groups.iter().map(|group| &group.trees[at]).collect();
        if trees.iter().all(|tree| tree.id == trees[0].id) {
            return true;
        }
        trees
            .iter()
            .map(|tree| tree.group.as_ref())
            .collect::<Option<Vec<&Group>>>()
            .is_none_or(|inner| named_alike_within(versions, members, &inner))
    })
}

/// `text` with its whitespace made one space.
fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// The slots of a gap between two aligned positions: `gap` of the slots so
/// far, and members `members` of `version`, which none of them writes alike.
fn place_gap(
    versions: &[Version<'_>],
    version: usize,
    gap: Vec<Slot>,
    members: Range<usize>,
    labels: Option<&[Vec<Label>]>,
) -> Vec<Slot> {
    let new: Vec<usize> = members.collect();
    let pairs = longest_common(gap.len(), new.len(), |s, m| {
        differs_inside_a_list(versions, &gap[s], (version, new[m]), labels)
    });
    let mut out = Vec::new();
    let mut gap: Vec<Option<Slot>> = gap.into_iter().map(Some).collect();
    let (mut s, mut m) = (0, 0);
    for &(ps, pm) in pairs.iter().chain(std::iter::once(&(gap.len(), new.len()))) {
        for slot in gap.iter_mut().take(ps).skip(s) {
            out.push(slot.take().expect("a slot"));
        }
        for &member in &new[m..pm] {
            out.push(Slot {
                groups: vec![Alike {
                    set: versions[version].set.clone(),
                    at: vec![(version, member)],
                }],
            });
        }
        if ps < gap.len() {
            let mut slot = gap[ps].take().expect("a slot");
            slot.groups.push(Alike {
                set: versions[version].set.clone(),
                at: vec![(version, new[pm])],
            });
            out.push(slot);
        }
        s = ps + 1;
        m = pm + 1;
    }
    out
}

/// Whether a member differs from a slot's first member only inside a group of
/// tokens they share at the same place and, with `labels` (when numbers are
/// folded), in numbers a fold may write; or, with `labels`, in such numbers
/// alone. Where they differ in numbers, the text that leads them must be alike
/// too, as [`takes`] asks of the members it aligns.
fn differs_inside_a_list(
    versions: &[Version<'_>],
    slot: &Slot,
    member: (usize, usize),
    labels: Option<&[Vec<Label>]>,
) -> bool {
    let (version, index) = slot.groups[0].at[0];
    let ours = &versions[version].list.members[index].trees;
    let theirs = &versions[member.0].list.members[member.1].trees;
    let Some(found) = differences(&[ours, theirs], labels.is_some()) else {
        return false;
    };
    if let Some(labels) = labels {
        if !found.numbers.is_empty()
            && labels[version][index].lead != labels[member.0][member.1].lead
        {
            return false;
        }
    }
    match found.others.as_slice() {
        [] => !found.numbers.is_empty(),
        [position] => matches!(
            (&ours[*position].group, &theirs[*position].group),
            (Some(a), Some(b)) if a.delimiter == b.delimiter
        ),
        _ => false,
    }
}

/// The pairs `(i, j)`, increasing in both, of a longest common subsequence of
/// two sequences of lengths `n` and `m` under `alike`.
fn longest_common(n: usize, m: usize, alike: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize)> {
    let mut table = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i][j] = if alike(i, j) {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if alike(i, j) && table[i][j] == table[i + 1][j + 1] + 1 {
            pairs.push((i, j));
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}
