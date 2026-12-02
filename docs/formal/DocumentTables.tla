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
(*                                                                         *)
(* The type of a row is the alias $row, which AppendixD's annotations read. *)
(***************************************************************************)

(*
  @typeAlias: row = [source: Str, kind: Str, events: Set(Seq(Str)), cond: Str,
                     target: Seq(Str), type: Str, content: Str];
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

=============================================================================
