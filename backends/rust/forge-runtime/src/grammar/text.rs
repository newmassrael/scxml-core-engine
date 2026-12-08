// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text read into a value by a grammar (docs/adr/0163, D6 and D12): one walker
//! over the plan the build folds from a text codec's rules, `no_std` with no
//! heap.
//!
//! The plan is `'static` tables the generator prints. The grammar's rules are
//! inlined into one tree of [`Node`]s, since a grammar the build accepts has no
//! cycle among its rules, and each place a token is read at is a [`Point`] with
//! the scanner of the terminals that can be read there (D2, item 4). A token is
//! read when a node first needs it, by the longest match of that node's
//! scanner, and held until the node that takes it: a decision reads the next
//! terminal and leaves it to the branch it chose (LL(1), D2 item 2). A point
//! whose scanner can read past a token's end without bound walks with Reps's
//! table, one for each such point, kept in the caller's workspace from one
//! token to the next ([`Tabulation::resume`]), so the read takes time linear in
//! the text.
//!
//! The value is written by the binder the generator prints for the codec's type
//! ([`Bind`]): each token at the site that binds it, and each option, list
//! element and alternative as it begins. The first refusal ends the read with
//! its code, the offset of the byte it is at, and the place in the value as the
//! steps to it (D6); the byte offsets of the text are its UTF-8 bytes.

use sce_portable_bytes::{ListStorage, SceString};
use sce_rust_regexp::Tabulation;

pub use super::Step;
pub use sce_rust_regexp::{is_unicode_version, StateId, Table};

/// The number of a terminal of a plan: a token or a literal of the grammar.
/// The numbers of a plan's terminals, nodes, points and sites are `u32`, which
/// no grammar a build can expand passes, so no plan is refused for its size.
pub type Terminal = u32;

/// The terminal a scanner reads where the text ends, at a point the end is
/// expected at.
pub const END: Terminal = Terminal::MAX;

/// The plan of a text codec: its tree of nodes, the points its tokens are read
/// at, and what a read of it needs of the caller.
#[derive(Clone, Copy, Debug)]
pub struct Plan<S: 'static> {
    /// Every node; a node names the nodes below it by their index here.
    pub nodes: &'static [Node],
    /// Every point; a node names the point it reads at by its index here.
    pub points: &'static [Point<S>],
    /// The node the text is read by, which ends where the text does.
    pub root: u32,
    /// The most steps a place a refusal names holds: the length `steps` is
    /// held to.
    pub depth: usize,
    /// The states of the scanners of the points that walk with Reps's table,
    /// summed.
    pub tabulated_states: usize,
    /// How many points walk with Reps's table.
    pub tabulated: usize,
}

/// A place in the plan a token is read at: the scanner of the terminals that
/// can come next there.
#[derive(Clone, Copy, Debug)]
pub struct Point<S: 'static> {
    /// The scanner, the product of the automata of the terminals expected
    /// here; `None` where only the end of the text is.
    pub table: Option<Table<'static, S>>,
    /// The terminal each accepting state of the scanner reads, by the state's
    /// number; a state that does not accept holds [`END`], which no read
    /// takes from it.
    pub ends: &'static [Terminal],
    /// Where the scanner's Reps's table is kept, when it walks with one.
    pub tabulation: Option<Tabulated>,
    /// Whether the end of the text may come here.
    pub end: bool,
}

/// Where in the workspace a point keeps its Reps's table: after the tables of
/// the points before it, whose scanners have `states_before` states and which
/// are `index` in number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tabulated {
    /// The states of the scanners of the tabulated points before this one.
    pub states_before: usize,
    /// How many tabulated points come before this one.
    pub index: usize,
}

/// One node of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// Each part in its order.
    Seq(&'static [u32]),
    /// A terminal read and bound to nothing.
    Literal { point: u32, terminal: Terminal },
    /// A terminal read and its text handed to the binder at `site`.
    Token {
        point: u32,
        terminal: Terminal,
        site: u32,
    },
    /// A member of a record, read by `body`: its name is the step a refusal
    /// inside it names it by.
    Field { member: &'static str, body: u32 },
    /// A value that is there when the next terminal is among `starts`, begun
    /// at `site`.
    Optional {
        point: u32,
        starts: &'static [Terminal],
        site: u32,
        body: u32,
    },
    /// A list of elements each read by its body.
    List(List),
    /// One alternative of several, chosen by the next terminal.
    Choice {
        point: u32,
        alternatives: &'static [Alternative],
    },
    /// The end of the text.
    End { point: u32 },
}

/// A list: an element is begun at `site` and read by `body`, each step to it
/// its index. The list is there when the next terminal at `first` is its
/// prefix, or with no prefix one that starts an element; after an element it
/// goes on at `next` when the next terminal is its separator, or with no
/// separator one that starts an element. It holds from `min` to `max`
/// elements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct List {
    pub first: u32,
    pub next: u32,
    pub starts: &'static [Terminal],
    pub prefix: Option<Terminal>,
    pub separator: Option<Terminal>,
    pub site: u32,
    pub body: u32,
    pub min: usize,
    pub max: usize,
}

/// An alternative of a [`Node::Choice`]: taken when the next terminal is among
/// `starts`, the terminals it predicts, and begun at `site` when it binds a
/// case or a variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alternative {
    pub starts: &'static [Terminal],
    pub site: Option<u32>,
    pub body: u32,
}

/// Why a read was refused, as the codes of `sce:std/lift/refusal_code.scxml`
/// name them (docs/adr/0163, D12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// The text at the offset is not what the grammar reads there
    /// (`unexpected`).
    Unexpected,
    /// A number past its type's range (`outOfRange`).
    OutOfRange,
    /// A text past its bound (`tooLong`).
    TooLong,
    /// A list past its bound (`tooMany`).
    TooMany,
    /// A list short of the count its type states (`tooFew`).
    TooFew,
    /// A text holding U+0000 (`nulInText`).
    NulInText,
}

/// Why a binder did not take a token: the code and the bound it broke. The
/// walker places it at the token's offset and the place the token is bound at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    code: Code,
    bound: Option<usize>,
}

impl Fault {
    /// A fault of `code`, naming `bound` where the code has one.
    pub const fn new(code: Code, bound: Option<usize>) -> Self {
        Fault { code, bound }
    }

    /// Why the token was not taken.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The bound it broke.
    pub fn bound(&self) -> Option<usize> {
        self.bound
    }
}

/// What writes the value a plan reads: the binder the generator prints for the
/// codec's type, one arm for each site of the plan.
pub trait Bind {
    /// The text of a token read at `site`, converted into the place it binds.
    fn token(&mut self, site: u32, lexeme: &str) -> Result<(), Fault>;

    /// The value at `site` begun: an option made present, a list's element
    /// added, or a union's case or an enum's variant chosen.
    fn begin(&mut self, site: u32) -> Result<(), Fault>;
}

/// A read refused: its code, the offset of the byte it is at, the place in the
/// value it names, and the bound broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refusal<'s> {
    code: Code,
    offset: usize,
    place: &'s [Step],
    bound: Option<usize>,
}

impl<'s> Refusal<'s> {
    /// Why the read was refused.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The offset, in bytes, of the least byte of the text the read refused at.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// The steps to the place refused: none for the whole value.
    pub fn place(&self) -> &'s [Step] {
        self.place
    }

    /// The bound broken: a text's for [`Code::TooLong`], a list's for
    /// [`Code::TooMany`] and [`Code::TooFew`].
    pub fn bound(&self) -> Option<usize> {
        self.bound
    }

    /// The place as an RFC 6901 pointer, by whole tokens: a token that does not
    /// fit what is left of `P` ends it. The build holds `P` to the longest
    /// pointer to a place of the type, so every pointer fits.
    pub fn pointer<const P: usize, S: ListStorage>(&self) -> SceString<P, S> {
        super::pointer(self.place)
    }
}

/// The bytes of workspace a read of a text of `len` bytes by a plan takes: the
/// Reps's tables of its tabulated points (`Plan::tabulated_states` states over
/// `Plan::tabulated` points), one bit for each byte and state, each table from
/// a byte of its own.
pub const fn workspace_bytes(len: usize, tabulated_states: usize, tabulated: usize) -> usize {
    len.saturating_mul(tabulated_states) / 8 + tabulated
}

/// Where a tabulated point's table starts in the workspace of a text of `len`
/// bytes. Each table before it takes at most one byte more than its bits, so
/// the tables do not overlap and the last ends within [`workspace_bytes`].
fn table_offset(len: usize, tabulated: Tabulated) -> usize {
    len.saturating_mul(tabulated.states_before) / 8 + tabulated.index
}

/// What a read takes of its caller beside the text (docs/adr/0208): `TABLES`
/// bytes for the Reps's tables of the plan's tabulated points and `DEPTH`
/// steps for the place a refusal names, held in one value the caller owns, so
/// a read takes no heap. A codec's unit names it at its plan's depth
/// (`Workspace<TABLES>`), and sizes `TABLES` for a text of up to `N` bytes
/// by its `workspace_bytes(N)`; a longer text is refused as [`Code::TooLong`]
/// at the longest the tables serve ([`read_in`]).
#[derive(Clone, Debug)]
pub struct Workspace<const TABLES: usize, const DEPTH: usize> {
    tables: [u8; TABLES],
    steps: [Step; DEPTH],
}

impl<const TABLES: usize, const DEPTH: usize> Workspace<TABLES, DEPTH> {
    /// A workspace of `TABLES` bytes of tables and `DEPTH` steps. Nothing in
    /// it is read before a read writes it.
    pub const fn new() -> Self {
        Workspace {
            tables: [0; TABLES],
            steps: [Step::Index(0); DEPTH],
        }
    }
}

impl<const TABLES: usize, const DEPTH: usize> Default for Workspace<TABLES, DEPTH> {
    fn default() -> Self {
        Self::new()
    }
}

/// The longest text, in bytes, whose read by a plan of `tabulated_states`
/// states over `tabulated` tabulated points fits `tables` bytes of
/// workspace: the greatest `len` with [`workspace_bytes`] of it at most
/// `tables`, every length where no point is tabulated, and `None` where the
/// tables hold less than the empty text needs.
pub const fn longest_text(
    tables: usize,
    tabulated_states: usize,
    tabulated: usize,
) -> Option<usize> {
    if tables < tabulated {
        return None;
    }
    if tabulated_states == 0 {
        return Some(usize::MAX);
    }
    // `len * states / 8 <= room` exactly where `len * states <= 8 * room + 7`.
    let room = tables - tabulated;
    Some(room.saturating_mul(8).saturating_add(7) / tabulated_states)
}

/// Read `text` by `plan` into the value `bind` writes, or refuse it: the first
/// stretch of the text the grammar does not read is [`Code::Unexpected`] at its
/// offset, and a token the binder does not take is refused at the token's
/// offset with the binder's code. `workspace` holds at least
/// [`workspace_bytes`] of the text's length, `steps` at least `plan.depth`
/// steps; neither is read before it is written. A refused read leaves the value
/// as far as the binder wrote it.
///
/// # Panics
///
/// Where `workspace` or `steps` is shorter than the plan needs, or the plan is
/// not a tree of its own nodes and points: a defect of the generator that
/// printed the plan and its call, not a text the caller could have made
/// otherwise.
pub fn read<'s, S: StateId + 'static, B: Bind + ?Sized>(
    plan: &Plan<S>,
    text: &str,
    workspace: &mut [u8],
    steps: &'s mut [Step],
    bind: &mut B,
) -> Result<(), Refusal<'s>> {
    let needed = workspace_bytes(text.len(), plan.tabulated_states, plan.tabulated);
    if steps.len() < plan.depth || workspace.len() < needed {
        disagrees();
    }
    workspace[..needed].fill(0);
    let mut walk = Walk {
        nodes: plan.nodes,
        points: plan.points,
        text,
        workspace: &mut workspace[..needed],
        steps: &mut *steps,
        bind,
        depth: 0,
        at: 0,
        ahead: None,
    };
    let stop = match walk.node(plan.root) {
        Ok(()) => return Ok(()),
        Err(stop) => stop,
    };
    let place: &'s [Step] = steps;
    Err(Refusal {
        code: stop.code,
        offset: stop.offset,
        place: &place[..stop.depth.min(place.len())],
        bound: stop.bound,
    })
}

/// Read `text` by `plan` into the value `bind` writes, in a workspace the
/// caller holds (docs/adr/0208): what a codec's unit's `read` calls, for a host
/// and a statechart's `<sce:lift codec>` alike. A text longer than the
/// workspace's tables serve ([`longest_text`]) is refused as
/// [`Code::TooLong`], the bound and the offset that length, the place the whole
/// value, and nothing is read; every other text is read as [`read`] reads it.
///
/// # Panics
///
/// Where `DEPTH` is less than `plan.depth`, or `TABLES` holds less than the
/// empty text needs: a codec's unit names its workspace at its plan's depth
/// and holds its tables to the empty text's at compile time, so either is a
/// defect of a call the unit did not print.
pub fn read_in<
    'w,
    S: StateId + 'static,
    B: Bind + ?Sized,
    const TABLES: usize,
    const DEPTH: usize,
>(
    plan: &Plan<S>,
    text: &str,
    workspace: &'w mut Workspace<TABLES, DEPTH>,
    bind: &mut B,
) -> Result<(), Refusal<'w>> {
    let Some(longest) = longest_text(TABLES, plan.tabulated_states, plan.tabulated) else {
        disagrees();
    };
    if text.len() > longest {
        return Err(Refusal {
            code: Code::TooLong,
            offset: longest,
            place: &[],
            bound: Some(longest),
        });
    }
    read(
        plan,
        text,
        &mut workspace.tables,
        &mut workspace.steps,
        bind,
    )
}

/// A token's text as a `string[N]`, its ASCII letters made small where `lower`
/// (`value="text"`, D3): refused as [`Code::NulInText`] where it holds U+0000
/// and as [`Code::TooLong`] where it is longer than `N` bytes.
pub fn text<const N: usize, S: ListStorage>(
    lexeme: &str,
    lower: bool,
) -> Result<SceString<N, S>, Fault> {
    if lexeme.contains('\0') {
        return Err(Fault::new(Code::NulInText, None));
    }
    if lexeme.len() > N {
        return Err(Fault::new(Code::TooLong, Some(N)));
    }
    let mut value = SceString::new();
    if lower {
        // Small ASCII letters are as long as the capital ones, so the text fits.
        for character in lexeme.chars() {
            if value.try_push_char(character.to_ascii_lowercase()).is_err() {
                disagrees();
            }
        }
    } else if value.try_push_str(lexeme).is_err() {
        disagrees();
    }
    Ok(value)
}

/// A token's text as a decimal numeral, a minus sign before a negative one
/// (`value="decimal"`, D3): refused as [`Code::OutOfRange`] where the number is
/// past the type's range.
///
/// # Panics
///
/// Where the text is not a numeral: the build accepts a token converted so only
/// where every text of its language is one, so it is a defect of the generator.
pub fn decimal<T: TryFrom<i128>>(lexeme: &str) -> Result<T, Fault> {
    integer(lexeme, 10)
}

/// A token's text as a hexadecimal numeral, its digits of either case
/// (`value="hex"`, D3): refused as [`Code::OutOfRange`] where the number is
/// past the type's range.
///
/// # Panics
///
/// As [`decimal`]'s, where the text is not a numeral.
pub fn hex<T: TryFrom<i128>>(lexeme: &str) -> Result<T, Fault> {
    integer(lexeme, 16)
}

fn integer<T: TryFrom<i128>>(lexeme: &str, radix: u32) -> Result<T, Fault> {
    let (negative, digits) = match lexeme.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, lexeme),
    };
    if digits.is_empty() {
        disagrees();
    }
    let past = Fault::new(Code::OutOfRange, None);
    let mut value: i128 = 0;
    for character in digits.chars() {
        let Some(digit) = character.to_digit(radix) else {
            disagrees();
        };
        let digit = i128::from(digit);
        let scaled = value.checked_mul(i128::from(radix)).ok_or(past)?;
        value = if negative {
            scaled.checked_sub(digit)
        } else {
            scaled.checked_add(digit)
        }
        .ok_or(past)?;
    }
    T::try_from(value).map_err(|_| past)
}

/// The end of a read whose plan, binder and call disagree: a defect of the
/// generator that printed them, which no text could have caused. Public so the
/// binder the generator prints ends the same way where a place its plan names
/// is not there.
#[cold]
#[inline(never)]
#[allow(
    clippy::panic,
    reason = "a plan and a binder that disagree are a generator's defect, which no caller can answer"
)]
pub fn disagrees() -> ! {
    panic!("a text grammar's plan disagrees with its binder or its call");
}

/// A token read and not yet taken.
#[derive(Clone, Copy, Debug)]
struct Lexeme {
    terminal: Terminal,
    start: usize,
    end: usize,
}

/// Why a walk stopped: the code, its offset, the depth of the place it names
/// (`steps[..depth]`), and the bound broken.
struct Stop {
    code: Code,
    offset: usize,
    depth: usize,
    bound: Option<usize>,
}

/// One read in progress.
struct Walk<'a, 'm, S: 'static, B: ?Sized> {
    nodes: &'static [Node],
    points: &'static [Point<S>],
    text: &'a str,
    workspace: &'m mut [u8],
    steps: &'m mut [Step],
    bind: &'m mut B,
    /// The steps the place being read holds.
    depth: usize,
    /// The offset after the last token taken.
    at: usize,
    /// The token read at `at` and not yet taken.
    ahead: Option<Lexeme>,
}

impl<S: StateId + 'static, B: Bind + ?Sized> Walk<'_, '_, S, B> {
    fn stop(&self, code: Code, offset: usize, bound: Option<usize>) -> Stop {
        Stop {
            code,
            offset,
            depth: self.depth,
            bound,
        }
    }

    /// Keep `step` as the way into the level below, where `steps` has room.
    fn enter(&mut self, step: Step) {
        if let Some(slot) = self.steps.get_mut(self.depth) {
            *slot = step;
        }
        self.depth += 1;
    }

    fn node(&mut self, id: u32) -> Result<(), Stop> {
        let nodes = self.nodes;
        let Some(node) = nodes.get(id as usize) else {
            disagrees();
        };
        match node {
            Node::Seq(parts) => {
                for &part in parts.iter() {
                    self.node(part)?;
                }
                Ok(())
            }
            Node::Literal { point, terminal } => self.take(*point, *terminal).map(|_| ()),
            Node::End { point } => self.take(*point, END).map(|_| ()),
            Node::Token {
                point,
                terminal,
                site,
            } => {
                let lexeme = self.take(*point, *terminal)?;
                let text = self.text;
                let Some(read) = text.get(lexeme.start..lexeme.end) else {
                    disagrees();
                };
                let taken = self.bind.token(*site, read);
                taken.map_err(|fault| self.stop(fault.code, lexeme.start, fault.bound))
            }
            Node::Field { member, body } => {
                self.enter(Step::Member(member));
                self.node(*body)?;
                self.depth -= 1;
                Ok(())
            }
            Node::Optional {
                point,
                starts,
                site,
                body,
            } => {
                let next = self.peek(*point)?;
                if starts.contains(&next.terminal) {
                    self.begin(*site, next.start)?;
                    self.node(*body)?;
                }
                Ok(())
            }
            Node::List(list) => self.list(list),
            Node::Choice {
                point,
                alternatives,
            } => {
                let next = self.peek(*point)?;
                let Some(chosen) = alternatives
                    .iter()
                    .find(|alternative| alternative.starts.contains(&next.terminal))
                else {
                    return Err(self.stop(Code::Unexpected, next.start, None));
                };
                if let Some(site) = chosen.site {
                    self.begin(site, next.start)?;
                }
                self.node(chosen.body)
            }
        }
    }

    fn list(&mut self, list: &List) -> Result<(), Stop> {
        let first = self.peek(list.first)?;
        let opens = match list.prefix {
            Some(prefix) => first.terminal == prefix,
            None => list.starts.contains(&first.terminal),
        };
        let mut count = 0;
        if opens {
            if let Some(prefix) = list.prefix {
                self.take(list.first, prefix)?;
            }
            loop {
                if count == list.max {
                    return Err(self.stop(Code::TooMany, self.at, Some(list.max)));
                }
                self.enter(Step::Index(count));
                self.begin(list.site, self.at)?;
                self.node(list.body)?;
                self.depth -= 1;
                count += 1;
                let next = self.peek(list.next)?;
                match list.separator {
                    Some(separator) if next.terminal == separator => {
                        self.take(list.next, separator)?;
                    }
                    Some(_) => break,
                    None if list.starts.contains(&next.terminal) => {}
                    None => break,
                }
            }
        }
        if count < list.min {
            return Err(self.stop(Code::TooFew, first.start, Some(list.min)));
        }
        Ok(())
    }

    fn begin(&mut self, site: u32, offset: usize) -> Result<(), Stop> {
        let begun = self.bind.begin(site);
        begun.map_err(|fault| self.stop(fault.code, offset, fault.bound))
    }

    /// The next token, `terminal`, taken: refused as [`Code::Unexpected`] where
    /// the next is another.
    fn take(&mut self, point: u32, terminal: Terminal) -> Result<Lexeme, Stop> {
        let lexeme = self.peek(point)?;
        if lexeme.terminal != terminal {
            return Err(self.stop(Code::Unexpected, lexeme.start, None));
        }
        self.ahead = None;
        self.at = lexeme.end;
        Ok(lexeme)
    }

    /// The next token, read by the scanner of `point` where none is held: the
    /// longest stretch from `at` one of its terminals reads, else the end where
    /// the text ends and may end here, else a refusal at `at`. Every terminal
    /// reads at least one byte (D2, item 1).
    fn peek(&mut self, point: u32) -> Result<Lexeme, Stop> {
        if let Some(lexeme) = self.ahead {
            return Ok(lexeme);
        }
        let points = self.points;
        let Some(point) = points.get(point as usize) else {
            disagrees();
        };
        let text = self.text.as_bytes();
        let munch = match (point.table, point.tabulation) {
            (None, _) => None,
            (Some(table), None) => table.longest_match(text, self.at, &mut ()),
            (Some(table), Some(tabulated)) => {
                let from = table_offset(text.len(), tabulated);
                let Some(storage) = self.workspace.get_mut(from..) else {
                    disagrees();
                };
                match Tabulation::resume(table, text, storage) {
                    Ok(mut walk) => walk.longest_match(self.at, &mut ()),
                    Err(_) => disagrees(),
                }
            }
        };
        let lexeme = match munch {
            Some(munch) if munch.end > self.at => {
                let Some(&terminal) = point.ends.get(munch.state.index()) else {
                    disagrees();
                };
                Lexeme {
                    terminal,
                    start: self.at,
                    end: munch.end,
                }
            }
            _ if point.end && self.at == text.len() => Lexeme {
                terminal: END,
                start: self.at,
                end: self.at,
            },
            _ => return Err(self.stop(Code::Unexpected, self.at, None)),
        };
        self.ahead = Some(lexeme);
        Ok(lexeme)
    }
}
