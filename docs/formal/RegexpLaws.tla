----------------------------- MODULE RegexpLaws -----------------------------
(***************************************************************************)
(* The laws of Values.tla's RegexpTest (docs/adr/0149, D1 to D3;           *)
(* docs/adr/0156, D17, amended 2026-12-09) over three automata the build   *)
(* compiles, each as the model prints it: the states numbered from 1, the  *)
(* ranges of the code points each reads, the state each goes on to (0 for  *)
(* none), the states each reaches reading nothing, its start and its       *)
(* accepting state. Each is the Thompson automaton sce-rust-regexp builds  *)
(* (backends/rust/regexp/src/nfa.rs and syntax.rs: a class's ranges sorted *)
(* and merged, a state made for each atom, split and quantifier in the     *)
(* order the text is read, the accepting state last):                      *)
(*   1  [a-z0-9][a-z0-9._-]*      a code, matches of code_admitted.scxml   *)
(*   2  [a-z0-9]+(-[a-z0-9]+)*    a package's key, matches of              *)
(*                                package_naming_refusal.scxml             *)
(*   3  a(b|c)*d                  one of those the model's printed         *)
(*                                automaton is held to the build's by, in  *)
(*                 sce-build/crates/formal/src/formal/static_terms.rs      *)
(* The first two are documents of a consumer, whose generated Rust runs    *)
(* the deterministic automaton made of the same one, over bytes            *)
(* (docs/adr/0149, D2, item 3). Over every text of at most three code      *)
(* points of four, matches is the language the expression writes, stated   *)
(* here apart from the automaton, and search is whether some part of the   *)
(* text matches; and the texts below answer as the build answers them.     *)
(*                                                                         *)
(* Values.tla's RegexpTest takes no part as a parameter, so each part is a *)
(* constant of this module, TRUE in what Values.tla formalises and FALSE   *)
(* in the defect a run of this module puts in its place:                   *)
(*   ClosureFollowed   a state goes on to every state it reaches reading   *)
(*                     nothing, else to itself alone, as a printed closure *)
(*                     that leaves the splits out                          *)
(*   WholeTextMatched  matches asks of the whole text, else of a part of   *)
(*                     it at its start                                     *)
(*   SearchAnywhere    search asks of a part anywhere in the text, else    *)
(*                     only of one at its start                            *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    ClosureFollowed,
    \* @type: Bool;
    WholeTextMatched,
    \* @type: Bool;
    SearchAnywhere

VARIABLES
    \* @type: Int;
    k,
    \* @type: Seq(Int);
    t

vars == <<k, t>>

\* The three automata, each with the four code points its texts are made of.
\* @type: Seq({reads: Seq(Set(<<Int, Int>>)), next: Seq(Int), closure: Seq(Set(Int)), start: Int, accept: Int, alphabet: Set(Int)});
Automata == <<
    \* [a-z0-9][a-z0-9._-]*: "a", ".", "-" and "!".
    [reads |-> <<{<<48, 57>>, <<97, 122>>},
                 {<<45, 46>>, <<48, 57>>, <<95, 95>>, <<97, 122>>},
                 {},
                 {}>>,
     next |-> <<3, 3, 0, 0>>,
     closure |-> <<{1}, {2}, {2, 3, 4}, {4}>>,
     start |-> 1,
     accept |-> 4,
     alphabet |-> {97, 46, 45, 33}],
    \* [a-z0-9]+(-[a-z0-9]+)*: "a", "0", "-" and ".".
    [reads |-> <<{<<48, 57>>, <<97, 122>>},
                 {},
                 {<<45, 45>>},
                 {<<48, 57>>, <<97, 122>>},
                 {},
                 {},
                 {}>>,
     next |-> <<2, 0, 4, 5, 0, 0, 0>>,
     closure |-> <<{1}, {1, 2, 3, 6, 7}, {3}, {4}, {3, 4, 5, 6, 7}, {3, 6, 7}, {7}>>,
     start |-> 1,
     accept |-> 7,
     alphabet |-> {97, 48, 45, 46}],
    \* a(b|c)*d: "a", "b", "c" and "d".
    [reads |-> <<{<<97, 97>>}, {<<98, 98>>}, {<<99, 99>>}, {}, {}, {<<100, 100>>}, {}>>,
     next |-> <<5, 5, 5, 0, 0, 7, 0>>,
     closure |-> <<{1}, {2}, {3}, {2, 3, 4}, {2, 3, 4, 5, 6}, {6}, {7}>>,
     start |-> 1,
     accept |-> 7,
     alphabet |-> {97, 98, 99, 100}]
>>

\* Every text of at most three code points of the set s.
\* @type: Set(Int) => Set(Seq(Int));
TextsOver(s) ==
    {<<>>} \cup {<<x>> : x \in s} \cup {<<x, y>> : x \in s, y \in s}
        \cup {<<x, y, z>> : x \in s, y \in s, z \in s}

Init == k \in DOMAIN Automata /\ t \in TextsOver(Automata[k].alphabet)

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* Whether the text x passes the test of automaton i, a search where search
\* is TRUE, as this run reads the automaton: RegexpTest, or, with
\* ClosureFollowed taken out, RegexpTest of the automaton whose every state
\* reaches only itself reading nothing.
\* @type: (Int, Bool, Seq(Int)) => Bool;
Run(i, search, x) ==
    LET automaton == Automata[i]
        \* @type: Int -> Set(Int);
        itself == [s \in 1..Len(automaton.closure) |-> {s}]
        closure == IF ClosureFollowed THEN automaton.closure
                   ELSE SeqOf(itself, Len(automaton.closure))
    IN RegexpTest(automaton.reads, automaton.next, closure, automaton.start,
                  automaton.accept, search, x)

\* Whether a part of the text x at its start passes matches of automaton i.
\* @type: (Int, Seq(Int)) => Bool;
StartMatches(i, x) == \E j \in 0..Len(x) : Run(i, FALSE, SubSeq(x, 1, j))

\* matches of automaton i as this run reads it.
\* @type: (Int, Seq(Int)) => Bool;
Matches(i, x) == IF WholeTextMatched THEN Run(i, FALSE, x) ELSE StartMatches(i, x)

\* search of automaton i as this run reads it.
\* @type: (Int, Seq(Int)) => Bool;
Search(i, x) == IF SearchAnywhere THEN Run(i, TRUE, x) ELSE StartMatches(i, x)

\* The code points [a-z0-9] writes.
\* @type: Set(Int);
Alnum == (48..57) \cup (97..122)

\* Whether the text x is in the language of the expression automaton i is
\* built from, stated apart from the automaton.
\* @type: (Int, Seq(Int)) => Bool;
InLanguage(i, x) ==
    CASE i = 1 ->
            /\ Len(x) >= 1
            /\ x[1] \in Alnum
            /\ \A j \in DOMAIN x : x[j] \in Alnum \cup {45, 46, 95}
      [] i = 2 ->
            /\ Len(x) >= 1
            /\ \A j \in DOMAIN x : x[j] \in Alnum \cup {45}
            /\ x[1] # 45
            /\ x[Len(x)] # 45
            /\ \A j \in 1..(Len(x) - 1) : ~(x[j] = 45 /\ x[j + 1] = 45)
      [] OTHER ->
            /\ Len(x) >= 2
            /\ x[1] = 97
            /\ x[Len(x)] = 100
            /\ \A j \in 2..(Len(x) - 1) : x[j] \in {98, 99}

\* matches is the language the expression writes.
MatchesTheLanguage == Matches(k, t) <=> InLanguage(k, t)

\* search is whether some part of the text, from its i-th code point to its
\* j-th, empty where j is i - 1, is in the language.
SearchIsSomePart ==
    Search(k, t) <=>
        \E i \in 1..(Len(t) + 1) : \E j \in (i - 1)..Len(t) : Run(k, FALSE, SubSeq(t, i, j))

\* Texts each test of an automaton answers, as the build's automaton and the
\* deterministic automaton a consumer's generated Rust runs answer them:
\* codes "pro-2" and "a_b.c" match, "-pro", "Pro", "" and "pro plan" do not,
\* and a code is found in "!!a!!" and in no part of "!-!"; keys "my-pkg2"
\* and "a" match, "my--pkg", "-pkg", "pkg-" and "my_pkg" do not, and a key
\* is found in "--x--" and not in "--"; "abcbd" and "ad" match a(b|c)*d,
\* "abcb" and "abxd" do not, and it is found in "zabcbdz" and not in "zab".
\* @type: Seq({automaton: Int, search: Bool, text: Seq(Int), accepted: Bool});
Tested == <<
    [automaton |-> 1, search |-> FALSE, text |-> <<112, 114, 111, 45, 50>>, accepted |-> TRUE],
    [automaton |-> 1, search |-> FALSE, text |-> <<97, 95, 98, 46, 99>>, accepted |-> TRUE],
    [automaton |-> 1, search |-> FALSE, text |-> <<45, 112, 114, 111>>, accepted |-> FALSE],
    [automaton |-> 1, search |-> FALSE, text |-> <<80, 114, 111>>, accepted |-> FALSE],
    [automaton |-> 1, search |-> FALSE, text |-> <<>>, accepted |-> FALSE],
    [automaton |-> 1, search |-> FALSE, text |-> <<112, 114, 111, 32, 112, 108, 97, 110>>, accepted |-> FALSE],
    [automaton |-> 1, search |-> TRUE, text |-> <<33, 33, 97, 33, 33>>, accepted |-> TRUE],
    [automaton |-> 1, search |-> TRUE, text |-> <<33, 45, 33>>, accepted |-> FALSE],
    [automaton |-> 2, search |-> FALSE, text |-> <<109, 121, 45, 112, 107, 103, 50>>, accepted |-> TRUE],
    [automaton |-> 2, search |-> FALSE, text |-> <<97>>, accepted |-> TRUE],
    [automaton |-> 2, search |-> FALSE, text |-> <<109, 121, 45, 45, 112, 107, 103>>, accepted |-> FALSE],
    [automaton |-> 2, search |-> FALSE, text |-> <<45, 112, 107, 103>>, accepted |-> FALSE],
    [automaton |-> 2, search |-> FALSE, text |-> <<112, 107, 103, 45>>, accepted |-> FALSE],
    [automaton |-> 2, search |-> FALSE, text |-> <<109, 121, 95, 112, 107, 103>>, accepted |-> FALSE],
    [automaton |-> 2, search |-> TRUE, text |-> <<45, 45, 120, 45, 45>>, accepted |-> TRUE],
    [automaton |-> 2, search |-> TRUE, text |-> <<45, 45>>, accepted |-> FALSE],
    [automaton |-> 3, search |-> FALSE, text |-> <<97, 98, 99, 98, 100>>, accepted |-> TRUE],
    [automaton |-> 3, search |-> FALSE, text |-> <<97, 100>>, accepted |-> TRUE],
    [automaton |-> 3, search |-> FALSE, text |-> <<97, 98, 99, 98>>, accepted |-> FALSE],
    [automaton |-> 3, search |-> FALSE, text |-> <<97, 98, 120, 100>>, accepted |-> FALSE],
    [automaton |-> 3, search |-> TRUE, text |-> <<122, 97, 98, 99, 98, 100, 122>>, accepted |-> TRUE],
    [automaton |-> 3, search |-> TRUE, text |-> <<122, 97, 98>>, accepted |-> FALSE]
>>

\* Each text answers as the build answers it.
ExamplesAsTheBuildTests ==
    \A e \in DOMAIN Tested :
        (IF Tested[e].search THEN Search(Tested[e].automaton, Tested[e].text)
         ELSE Matches(Tested[e].automaton, Tested[e].text))
            = Tested[e].accepted

=============================================================================
