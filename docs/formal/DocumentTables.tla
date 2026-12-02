--------------------------- MODULE DocumentTables ---------------------------
(***************************************************************************)
(* The words a document's tables are written in, which AppendixD reads    *)
(* (docs/adr/0115, D7; docs/adr/0156, D17): a row of the transitions, the  *)
(* initial transition of a compound state or of the document, the default  *)
(* transition of a <history>, and the names that stand for no condition,   *)
(* no content and no state. A module of one document extends this one and  *)
(* the value modules, writes its tables in their words, and gives them to  *)
(* AppendixD by instantiating it, so the words come before the instance.   *)
(* It has no parameter, so every module that reads it reads one meaning.   *)
(* It also derives from the tables the structure AppendixD reads beside    *)
(* them (StructureOf), which a module of one document defines once.        *)
(*                                                                         *)
(* The type of a row is the alias $row, and of the structure $structure,   *)
(* which AppendixD's annotations read.                                     *)
(***************************************************************************)

LOCAL INSTANCE Integers
LOCAL INSTANCE Sequences
LOCAL INSTANCE Apalache

(*
  @typeAlias: row = {source: Str, kind: Str, events: Set(Seq(Str)), cond: Str,
                     target: Seq(Str), type: Str, content: Str};
  @typeAlias: structure = {path: Str -> Seq(Str), ancestors: Str -> Set(Str),
                           rows: Str -> Seq(Int), initial: Str -> Int,
                           default: Str -> Int};
*)
DocumentTablesTypes == TRUE

\* What getProperAncestors(s, null) is given, and the outcome before the end.
\* It is no XML name, so it is no document's state.
\* @type: Str;
None == "<none>"

\* A transition with no condition, and a block of no content.
\* @type: Str;
NoCond == ""
\* @type: Str;
NoContent == ""

\* The rows of a document's transition table, as the generator writes them:
\* its source, its event descriptors (each the sequence of the tokens of its
\* prefix, <<"*">> for one that matches every event), its condition, its
\* targets, its type, and its block.
\* @type: (Str, Set(Seq(Str)), Str, Seq(Str), Str) => $row;
Transition(source, events, cond, target, content) ==
    [source |-> source, kind |-> "transition", events |-> events, cond |-> cond,
     target |-> target, type |-> "external", content |-> content]

\* @type: (Str, Set(Seq(Str)), Str, Seq(Str), Str) => $row;
InternalTransition(source, events, cond, target, content) ==
    [Transition(source, events, cond, target, content) EXCEPT !.type = "internal"]

\* The <initial> transition of a compound state, or of the document when the
\* source is Root (§scxml-D-interpret converts each initial attribute to one).
\* @type: (Str, Seq(Str), Str) => $row;
Initial(source, target, content) ==
    [Transition(source, {}, NoCond, target, content) EXCEPT !.kind = "initial"]

\* The default transition of a <history>.
\* @type: (Str, Seq(Str), Str) => $row;
HistoryDefault(history, target, content) ==
    [Transition(history, {}, NoCond, target, content) EXCEPT !.kind = "default"]

\* What AppendixD reads of a document beside its tables, derived from the
\* states, their parents, the document order, the rows and the scxml element
\* root: the proper ancestors of each state and of root, the parent first and
\* root last (path), and the set of them (ancestors); the numbers of the rows
\* written in each, in document order (rows); and the number of the row of
\* the initial transition of each (initial) and of the default transition of
\* each history (default), or 0 where it has none. The ancestors are one fold
\* over the document order, which holds a parent before its children, so
\* each path is its parent's with the parent in front; a row is found by one
\* fold over the rows.
\*
\* A module of one document defines its structure by a name of its own, from
\* its own tables, declares Structure as a constant AppendixD reads by name,
\* and its configuration gives it by that definition
\* (Structure <- DocStructure), as it gives each table. TLC evaluates once,
\* before it explores, a constant definition of a module that is instantiated
\* with no parameter, and evaluates a definition of AppendixD, which is
\* instantiated with its parameters, again wherever it is read: a fold there
\* would run at every test of ancestry, at the bottom of the step that tests
\* it. AppendixD's TablesHold holds the structure it is given to be this one.
\* @type: (Set(Str), Str -> Str, Seq(Str), Seq($row), Str) => $structure;
StructureOf(states, parent, order, rows, root) ==
    LET \* @type: (Str -> Seq(Str), Str) => Str -> Seq(Str);
        PathStep(sofar, s) == [sofar EXCEPT ![s] = <<parent[s]>> \o sofar[parent[s]]]
        paths == ApaFoldSeqLeft(PathStep, [s \in states \cup {root} |-> <<>>], order)
        \* @type: (Seq(Int), $row) => Seq(Int);
        NumberRow(numbers, row) == Append(numbers, Len(numbers) + 1)
        numbered == ApaFoldSeqLeft(NumberRow, <<>>, rows)
        \* @type: (Str, Str) => Int;
        FirstRow(s, k) ==
            LET \* @type: ({seen: Int, found: Int}, $row) => {seen: Int, found: Int};
                LookRow(acc, row) ==
                    [seen |-> acc.seen + 1,
                     found |-> IF acc.found = 0 /\ row.kind = k /\ row.source = s
                               THEN acc.seen + 1 ELSE acc.found]
            IN ApaFoldSeqLeft(LookRow, [seen |-> 0, found |-> 0], rows).found
        \* @type: Str => Seq(Int);
        WrittenRows(s) ==
            LET \* @type: Int => Bool;
                WrittenIn(r) == rows[r].source = s /\ rows[r].kind = "transition"
            IN SelectSeq(numbered, WrittenIn)
    IN [path |-> paths,
        ancestors |-> [s \in states \cup {root} |-> {paths[s][i] : i \in DOMAIN paths[s]}],
        rows |-> [s \in states \cup {root} |-> WrittenRows(s)],
        initial |-> [s \in states \cup {root} |-> FirstRow(s, "initial")],
        default |-> [s \in states |-> FirstRow(s, "default")]]

=============================================================================
