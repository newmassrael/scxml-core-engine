// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text is read into a value by the plan of its grammar (docs/adr/0163, D6 and
//! D12): the walker reads each token by the longest match of the scanner of the
//! place it is at, takes each decision by the next terminal, hands each token to
//! the binder, and refuses a text at the least offset it does not read, naming
//! the place in the value. The plan here is the one a version of Semantic
//! Versioning 2.0.0 is read by, its scanners made with the build's operations
//! as the build makes them; the read itself takes nothing from the heap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;

use sce_forge_runtime::grammar::text::{
    decimal, disagrees, hex, longest_text, read, read_in, text, workspace_bytes, Alternative, Bind,
    Code, Fault, List, Node, Plan, Point, Refusal, Table, Tabulated, Terminal, Workspace, END,
};
use sce_forge_runtime::grammar::Step;
use sce_portable_bytes::{BoundedList, Inline, SceString};
use sce_rust_regexp::{Compiled, Dfa, Printed, Test};

/// Counts the allocations made on each thread, so a test reads only its own.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<u64> = const { Cell::new(0) };
}

// Every call goes to the system allocator unchanged; the count is a thread-local cell that needs
// no allocation of its own.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.with(Cell::get)
}

// The terminals of the grammar.
const NUMBER: Terminal = 0;
const DOT: Terminal = 1;
const DASH: Terminal = 2;
const PLUS: Terminal = 3;
const ALPHANUMERIC: Terminal = 4;
const IDENTIFIER: Terminal = 5;

/// Each terminal's expression, as SemVer 2.0.0's grammar writes them: a numeric
/// identifier has no leading zero (item 9), an alphanumeric one holds a
/// character that is not a digit, and a build identifier is any run.
const EXPRESSIONS: [(Terminal, &str); 6] = [
    (NUMBER, "0|[1-9][0-9]*"),
    (DOT, "\\."),
    (DASH, "-"),
    (PLUS, "\\+"),
    (ALPHANUMERIC, "[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*"),
    (IDENTIFIER, "[0-9A-Za-z-]+"),
];

// The sites the binder writes at.
const MAJOR: u32 = 0;
const MINOR: u32 = 1;
const PATCH: u32 = 2;
const PRE: u32 = 3;
const NUMERIC: u32 = 4;
const NUMERIC_NUMBER: u32 = 5;
const TEXTUAL: u32 = 6;
const TEXTUAL_TEXT: u32 = 7;
const BUILD: u32 = 8;
const BUILD_TEXT: u32 = 9;

type Text = SceString<8, Inline>;

#[derive(Debug, PartialEq)]
enum Identifier {
    Numeric(u64),
    Alphanumeric(Text),
}

#[derive(Debug, Default, PartialEq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: BoundedList<Identifier, 4, Inline>,
    build: BoundedList<Text, 2, Inline>,
}

impl Version {
    fn identifier(&mut self) -> &mut Identifier {
        match self.pre.as_mut_slice().last_mut() {
            Some(identifier) => identifier,
            None => disagrees(),
        }
    }
}

impl Bind for Version {
    fn token(&mut self, site: u32, lexeme: &str) -> Result<(), Fault> {
        match site {
            MAJOR => self.major = decimal(lexeme)?,
            MINOR => self.minor = decimal(lexeme)?,
            PATCH => self.patch = decimal(lexeme)?,
            NUMERIC_NUMBER => match self.identifier() {
                Identifier::Numeric(number) => *number = decimal(lexeme)?,
                Identifier::Alphanumeric(_) => disagrees(),
            },
            TEXTUAL_TEXT => match self.identifier() {
                Identifier::Alphanumeric(held) => *held = text(lexeme, false)?,
                Identifier::Numeric(_) => disagrees(),
            },
            BUILD_TEXT => match self.build.as_mut_slice().last_mut() {
                Some(held) => *held = text(lexeme, false)?,
                None => disagrees(),
            },
            _ => disagrees(),
        }
        Ok(())
    }

    fn begin(&mut self, site: u32) -> Result<(), Fault> {
        match site {
            PRE => {
                if self.pre.push(Identifier::Numeric(0)).is_err() {
                    disagrees();
                }
            }
            NUMERIC => *self.identifier() = Identifier::Numeric(0),
            TEXTUAL => *self.identifier() = Identifier::Alphanumeric(Text::new()),
            BUILD => {
                if self.build.push(Text::new()).is_err() {
                    disagrees();
                }
            }
            _ => disagrees(),
        }
        Ok(())
    }
}

/// The scanner of the terminals `expected`: the product of their minimal automata,
/// each accepting state reading the first terminal that accepts there, printed,
/// with the terminal each printed state reads.
fn scanner(expected: &[Terminal]) -> (Table<'static, u32>, &'static [Terminal]) {
    let automata: Vec<(Terminal, Dfa)> = expected
        .iter()
        .map(|&terminal| {
            let (_, expression) = EXPRESSIONS[terminal as usize];
            let dfa = Compiled::new(expression, 256)
                .expect("an I-Regexp")
                .deterministic(Test::Matches, 4096)
                .expect("within the bound")
                .minimal();
            (terminal, dfa)
        })
        .collect();
    let start: Vec<u32> = automata.iter().map(|(_, dfa)| dfa.start()).collect();
    let mut number: HashMap<Vec<u32>, u32> = HashMap::from([(start.clone(), 0)]);
    let mut order = vec![start];
    let mut next = Vec::new();
    let mut head = 0;
    while let Some(state) = order.get(head).cloned() {
        head += 1;
        for byte in 0..=u8::MAX {
            let to: Vec<u32> = automata
                .iter()
                .zip(&state)
                .map(|((_, dfa), at)| dfa.step(*at, byte))
                .collect();
            let count = order.len() as u32;
            let to_number = *number.entry(to.clone()).or_insert(count);
            if to_number == count {
                order.push(to);
            }
            next.push(to_number);
        }
    }
    let reads = |state: &[u32]| {
        automata
            .iter()
            .zip(state)
            .find_map(|((terminal, dfa), at)| dfa.accepts(*at).then_some(*terminal))
    };
    let accepting = order
        .iter()
        .map(|state| reads(state.as_slice()).is_some())
        .collect();
    let product = Dfa::new(0, next, accepting).expect("the product's parts agree");
    let (printed, numbers) = product.print_numbered();
    let mut ends = vec![END; printed.accepting().len()];
    for (state, printed_number) in numbers.iter().enumerate() {
        if let (Some(at), Some(terminal)) = (printed_number, reads(order[state].as_slice())) {
            ends[*at as usize] = terminal;
        }
    }
    let printed: &'static Printed = Box::leak(Box::new(printed));
    (printed.table(), Box::leak(ends.into_boxed_slice()))
}

/// The plan of a version, each point tabulated where `tabulate` says, as the
/// build tabulates one whose scanner reads past a token without bound.
fn plan(tabulate: impl Fn(usize, &[Terminal]) -> bool) -> Plan<u32> {
    // The points: the terminals expected at each, and whether the text may end there.
    let expected: [(&[Terminal], bool); 9] = [
        (&[NUMBER], false),
        (&[DOT], false),
        (&[DASH, PLUS], true),
        (&[NUMBER, ALPHANUMERIC], false),
        (&[DOT, PLUS], true),
        (&[PLUS], true),
        (&[IDENTIFIER], false),
        (&[DOT], true),
        (&[], true),
    ];
    let [number, dot, pre_first, identifier, pre_next, build_first, build_identifier, build_next, end] =
        [0u32, 1, 2, 3, 4, 5, 6, 7, 8];
    let mut points = Vec::new();
    let (mut states_before, mut index) = (0, 0);
    for (at, (terminals, ends_here)) in expected.iter().enumerate() {
        let (table, ends) = if terminals.is_empty() {
            (None, &[][..])
        } else {
            let (table, ends) = scanner(terminals);
            (Some(table), ends)
        };
        let tabulation = match table {
            Some(table) if tabulate(at, terminals) => {
                let tabulated = Tabulated {
                    states_before,
                    index,
                };
                states_before += table.states();
                index += 1;
                Some(tabulated)
            }
            _ => None,
        };
        points.push(Point {
            table,
            ends,
            tabulation,
            end: *ends_here,
        });
    }

    let mut nodes = Vec::new();
    let mut add = |node: Node| {
        nodes.push(node);
        (nodes.len() - 1) as u32
    };
    let field = |add: &mut dyn FnMut(Node) -> u32, member: &'static str, site: u32| {
        let token = add(Node::Token {
            point: number,
            terminal: NUMBER,
            site,
        });
        add(Node::Field {
            member,
            body: token,
        })
    };
    let major = field(&mut add, "major", MAJOR);
    let minor = field(&mut add, "minor", MINOR);
    let patch = field(&mut add, "patch", PATCH);
    let separator = add(Node::Literal {
        point: dot,
        terminal: DOT,
    });
    let numeric = add(Node::Token {
        point: identifier,
        terminal: NUMBER,
        site: NUMERIC_NUMBER,
    });
    let numeric = add(Node::Field {
        member: "number",
        body: numeric,
    });
    let textual = add(Node::Token {
        point: identifier,
        terminal: ALPHANUMERIC,
        site: TEXTUAL_TEXT,
    });
    let textual = add(Node::Field {
        member: "text",
        body: textual,
    });
    let choice = add(Node::Choice {
        point: identifier,
        alternatives: Box::leak(Box::new([
            Alternative {
                starts: &[NUMBER],
                site: Some(NUMERIC),
                body: numeric,
            },
            Alternative {
                starts: &[ALPHANUMERIC],
                site: Some(TEXTUAL),
                body: textual,
            },
        ])),
    });
    let pre = add(Node::List(List {
        first: pre_first,
        next: pre_next,
        starts: &[NUMBER, ALPHANUMERIC],
        prefix: Some(DASH),
        separator: Some(DOT),
        site: PRE,
        body: choice,
        min: 0,
        max: 4,
    }));
    let pre = add(Node::Field {
        member: "pre",
        body: pre,
    });
    let build_text = add(Node::Token {
        point: build_identifier,
        terminal: IDENTIFIER,
        site: BUILD_TEXT,
    });
    let build = add(Node::List(List {
        first: build_first,
        next: build_next,
        starts: &[IDENTIFIER],
        prefix: Some(PLUS),
        separator: Some(DOT),
        site: BUILD,
        body: build_text,
        min: 0,
        max: 2,
    }));
    let build = add(Node::Field {
        member: "build",
        body: build,
    });
    let end = add(Node::End { point: end });
    let parts = [major, separator, minor, separator, patch, pre, build, end];
    let root = add(Node::Seq(Box::leak(Box::new(parts))));
    Plan {
        nodes: Box::leak(nodes.into_boxed_slice()),
        points: Box::leak(points.into_boxed_slice()),
        root,
        depth: 3,
        tabulated_states: states_before,
        tabulated: index,
    }
}

/// The plan as the build makes it: the one point whose scanner reads past a token
/// without bound, a numeric identifier against an alphanumeric one, tabulated.
fn version_plan() -> Plan<u32> {
    plan(|_, terminals| *terminals == [NUMBER, ALPHANUMERIC])
}

/// What a refusal says: its code, offset, pointer and bound.
type Said = (Code, usize, String, Option<usize>);

fn said(refusal: Refusal<'_>) -> Said {
    (
        refusal.code(),
        refusal.offset(),
        refusal.pointer::<64, Inline>().as_str().to_string(),
        refusal.bound(),
    )
}

/// The version `plan` reads from `text`, or what its refusal says.
fn read_version(plan: &Plan<u32>, text: &str) -> Result<Version, Said> {
    let mut workspace =
        vec![0u8; workspace_bytes(text.len(), plan.tabulated_states, plan.tabulated)];
    let mut steps = [Step::Index(0); 3];
    let mut version = Version::default();
    read(plan, text, &mut workspace, &mut steps, &mut version).map_err(said)?;
    Ok(version)
}

fn text8(value: &str) -> Text {
    Text::from_text(value).expect("within the bound")
}

fn version(major: u64, minor: u64, patch: u64, pre: Vec<Identifier>, build: &[&str]) -> Version {
    Version {
        major,
        minor,
        patch,
        pre: BoundedList::try_from_iter(pre).expect("within the bound"),
        build: BoundedList::try_from_iter(build.iter().copied().map(text8))
            .expect("within the bound"),
    }
}

#[test]
fn a_version_is_read_into_its_parts() {
    let plan = version_plan();
    assert_eq!(
        read_version(&plan, "1.4.0-beta.2+build.7"),
        Ok(version(
            1,
            4,
            0,
            vec![
                Identifier::Alphanumeric(text8("beta")),
                Identifier::Numeric(2)
            ],
            &["build", "7"],
        ))
    );
    assert_eq!(
        read_version(&plan, "1.0.0"),
        Ok(version(1, 0, 0, vec![], &[]))
    );
    assert_eq!(
        read_version(&plan, "0.0.0+001"),
        Ok(version(0, 0, 0, vec![], &["001"]))
    );
    // The longest match: `0alpha` is one alphanumeric identifier, not `0` and a rest.
    assert_eq!(
        read_version(&plan, "1.0.0-0alpha.x-y"),
        Ok(version(
            1,
            0,
            0,
            vec![
                Identifier::Alphanumeric(text8("0alpha")),
                Identifier::Alphanumeric(text8("x-y")),
            ],
            &[],
        ))
    );
    assert_eq!(
        read_version(&plan, "18446744073709551615.0.0"),
        Ok(version(u64::MAX, 0, 0, vec![], &[]))
    );
}

#[test]
fn a_text_the_grammar_does_not_read_is_refused_at_its_least_offset() {
    let plan = version_plan();
    let unexpected = |offset: usize, pointer: &str| -> Result<Version, Said> {
        Err((Code::Unexpected, offset, pointer.to_string(), None))
    };
    // A leading zero (SemVer item 2): `0` is read, and `1` is not a dot.
    assert_eq!(read_version(&plan, "01.2.3"), unexpected(1, ""));
    // And in a numeric identifier of a pre-release (item 9).
    assert_eq!(read_version(&plan, "1.2.3-01"), unexpected(7, "/pre"));
    // A token's place is the field it is read into.
    assert_eq!(read_version(&plan, ""), unexpected(0, "/major"));
    assert_eq!(read_version(&plan, "1.2"), unexpected(3, ""));
    assert_eq!(read_version(&plan, "1.2.3-"), unexpected(6, "/pre/0"));
    assert_eq!(read_version(&plan, "1.2.3+"), unexpected(6, "/build/0"));
    assert_eq!(read_version(&plan, "1.2.3-a..b"), unexpected(8, "/pre/1"));
    assert_eq!(read_version(&plan, "1.2.3 "), unexpected(5, "/pre"));
}

#[test]
fn a_token_the_binder_does_not_take_is_refused_at_its_offset_and_place() {
    let plan = version_plan();
    assert_eq!(
        read_version(&plan, "18446744073709551616.0.0"),
        Err((Code::OutOfRange, 0, "/major".to_string(), None))
    );
    assert_eq!(
        read_version(&plan, "1.0.0-99999999999999999999"),
        Err((Code::OutOfRange, 6, "/pre/0/number".to_string(), None))
    );
    assert_eq!(
        read_version(&plan, "1.0.0+abcdefghi"),
        Err((Code::TooLong, 6, "/build/0".to_string(), Some(8)))
    );
    assert_eq!(
        read_version(&plan, "1.0.0-a.abcdefghi"),
        Err((Code::TooLong, 8, "/pre/1/text".to_string(), Some(8)))
    );
}

#[test]
fn a_list_is_held_to_its_bounds() {
    let plan = version_plan();
    assert_eq!(
        read_version(&plan, "1.0.0+a.b.c"),
        Err((Code::TooMany, 10, "/build".to_string(), Some(2)))
    );
    assert_eq!(
        read_version(&plan, "1.0.0-a.b.c.d.e"),
        Err((Code::TooMany, 14, "/pre".to_string(), Some(4)))
    );
    assert!(read_version(&plan, "1.0.0-a.b.c.d+x.y").is_ok());

    // A list of at least one element is refused where it is not, at the offset it would
    // start at.
    let mut least = version_plan();
    let nodes: Vec<Node> = least
        .nodes
        .iter()
        .map(|node| match node {
            Node::List(list) if list.site == BUILD => Node::List(List { min: 1, ..*list }),
            other => *other,
        })
        .collect();
    least.nodes = Box::leak(nodes.into_boxed_slice());
    assert_eq!(
        read_version(&least, "1.0.0-rc.1"),
        Err((Code::TooFew, 10, "/build".to_string(), Some(1)))
    );
    assert!(read_version(&least, "1.0.0-rc.1+x").is_ok());
}

#[test]
fn every_point_tabulated_or_none_reads_as_the_plan_does() {
    let texts = [
        "1.4.0-beta.2+build.7",
        "1.0.0-0alpha.x-y",
        "1.2.3-01",
        "1.0.0-00000000000000000000000000x",
        "1.0.0-0000000000000000000000000000",
        "1.0.0-a.1.b.2+c.d",
        "1.0.0+a.b.c",
        "01.2.3",
        "1.0.0-",
    ];
    let as_built = version_plan();
    let every = plan(|_, _| true);
    let none = plan(|_, _| false);
    assert_eq!(every.tabulated, 8);
    for text in texts {
        let read = read_version(&as_built, text);
        assert_eq!(read_version(&every, text), read, "{text}");
        assert_eq!(read_version(&none, text), read, "{text}");
    }
}

#[test]
fn a_workspace_is_cleared_before_it_is_read() {
    let plan = version_plan();
    let text = "1.0.0-beta.0x";
    let mut workspace =
        vec![0xffu8; workspace_bytes(text.len(), plan.tabulated_states, plan.tabulated)];
    let mut steps = [Step::Index(0); 3];
    let mut version = Version::default();
    assert_eq!(
        read(&plan, text, &mut workspace, &mut steps, &mut version).map_err(said),
        Ok(())
    );
    assert_eq!(
        version.pre.as_slice(),
        &[
            Identifier::Alphanumeric(text8("beta")),
            Identifier::Alphanumeric(text8("0x")),
        ]
    );
}

#[test]
#[should_panic(expected = "disagrees")]
fn steps_shorter_than_the_plan_are_a_defect_of_the_call() {
    let plan = version_plan();
    let mut steps = [Step::Index(0); 2];
    let mut version = Version::default();
    let _ = read(&plan, "1.0.0", &mut [], &mut steps, &mut version);
}

/// docs/adr/0208: the longest text a workspace's tables serve is the greatest
/// length whose tables fit them, every length where no point is tabulated, and
/// none where the tables hold less than the empty text's. Turns red if
/// `longest_text` names a length one byte off either way.
#[test]
fn the_longest_text_a_workspace_serves_is_the_last_whose_tables_fit() {
    for states in 1..=20 {
        for tabulated in 0..=3 {
            for tables in tabulated..tabulated + 40 {
                let longest = longest_text(tables, states, tabulated)
                    .expect("the tables hold the empty text's");
                assert!(
                    workspace_bytes(longest, states, tabulated) <= tables,
                    "{states} states, {tabulated} points, {tables} bytes: {longest} fits"
                );
                assert!(
                    workspace_bytes(longest + 1, states, tabulated) > tables,
                    "{states} states, {tabulated} points, {tables} bytes: {longest} is the last"
                );
            }
        }
    }
    assert_eq!(longest_text(0, 3, 1), None);
    assert_eq!(longest_text(0, 0, 0), Some(usize::MAX));
}

/// docs/adr/0208: a read in a workspace the caller holds reads every text its
/// tables serve as `read` reads it, and refuses a longer one as too long at the
/// longest it serves, naming the whole value and reading nothing. Turns red if
/// `read_in` reads past its tables, refuses a text that fits, or names another
/// bound, offset or place.
#[test]
fn a_workspace_reads_the_texts_its_tables_serve_and_refuses_a_longer_one() {
    let plan = version_plan();
    let mut workspace = Workspace::<64, 3>::new();
    let longest = longest_text(64, plan.tabulated_states, plan.tabulated)
        .expect("the tables hold the empty text's");
    assert!(longest > 16, "the tables serve a text of {longest} bytes");

    let text = "1.4.0-beta.2+build.7";
    let mut version = Version::default();
    assert_eq!(
        read_in(&plan, text, &mut workspace, &mut version).map_err(said),
        Ok(())
    );
    assert_eq!(Ok(version), read_version(&plan, text));

    // The longest text the tables serve is read: its identifier passes the
    // bound of 8 the binder holds it to, refused at its own offset.
    let fits = format!("1.0.0-{}", "a".repeat(longest - 6));
    assert_eq!(
        read_in(&plan, &fits, &mut workspace, &mut Version::default()).map_err(said),
        Err((Code::TooLong, 6, "/pre/0/text".to_string(), Some(8)))
    );
    // One byte more is past the tables, refused before anything is read.
    let past = format!("1.0.0-{}", "a".repeat(longest - 5));
    let mut untouched = Version::default();
    assert_eq!(
        read_in(&plan, &past, &mut workspace, &mut untouched).map_err(said),
        Err((Code::TooLong, longest, String::new(), Some(longest)))
    );
    assert_eq!(untouched, Version::default(), "nothing was read");
}

#[test]
#[should_panic(expected = "disagrees")]
fn a_workspace_shallower_than_the_plan_is_a_defect_of_the_call() {
    let plan = version_plan();
    let mut workspace = Workspace::<64, 2>::new();
    let _ = read_in(&plan, "1.0.0", &mut workspace, &mut Version::default());
}

#[test]
fn a_read_takes_nothing_from_the_heap() {
    let plan = version_plan();
    let text = "1.4.0-beta.2+build.7";
    let mut workspace = [0u8; 64];
    let mut steps = [Step::Index(0); 3];
    let mut version = Version::default();
    let refused = "1.2.3-a.b.c.d.e";
    let mut other = Version::default();
    let before = allocations();
    let read_whole = read(&plan, text, &mut workspace, &mut steps, &mut version).is_ok();
    let refusal = read(&plan, refused, &mut workspace, &mut steps, &mut other)
        .err()
        .map(|refusal| (refusal.code(), refusal.offset()));
    let mut held = Workspace::<64, 3>::new();
    let mut again = Version::default();
    let read_in_held = read_in(&plan, text, &mut held, &mut again).is_ok();
    let after = allocations();
    assert_eq!(after - before, 0, "the read allocated");
    assert!(read_whole);
    assert!(read_in_held);
    assert_eq!(refusal, Some((Code::TooMany, 14)));
}

#[test]
fn a_tokens_text_is_converted_into_its_type_or_refused() {
    assert_eq!(text::<8, Inline>("AbC-9", true), Ok(text8("abc-9")));
    assert_eq!(text::<8, Inline>("AbC-9", false), Ok(text8("AbC-9")));
    assert_eq!(
        text::<4, Inline>("abcde", false),
        Err(Fault::new(Code::TooLong, Some(4)))
    );
    assert_eq!(
        text::<8, Inline>("a\0b", false),
        Err(Fault::new(Code::NulInText, None))
    );
    assert_eq!(decimal::<i8>("-128"), Ok(-128));
    assert_eq!(decimal::<i8>("127"), Ok(127));
    assert_eq!(
        decimal::<i8>("128"),
        Err(Fault::new(Code::OutOfRange, None))
    );
    assert_eq!(decimal::<u8>("-1"), Err(Fault::new(Code::OutOfRange, None)));
    assert_eq!(decimal::<u64>("0018446744073709551615"), Ok(u64::MAX));
    assert_eq!(
        decimal::<i128>("170141183460469231731687303715884105728"),
        Err(Fault::new(Code::OutOfRange, None))
    );
    assert_eq!(hex::<u8>("fF"), Ok(255));
    assert_eq!(hex::<u8>("100"), Err(Fault::new(Code::OutOfRange, None)));
    assert_eq!(hex::<u32>("DEADbeef"), Ok(0xdead_beef));
}
