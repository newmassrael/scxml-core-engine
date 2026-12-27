--------------------------- MODULE JsonObjectLaws ---------------------------
(***************************************************************************)
(* The laws of what Values.tla reads of a JSON object of no schema         *)
(* (docs/adr/0163, "Amendment (2026-12-27)", V5): JsonMember, which is     *)
(* member() of a document, and JsonContains, whether one object holds the  *)
(* members of another. Both are held to every case of                      *)
(* tests/json_text/json_object_members.json, the table a lane's runtime    *)
(* answers, so a model and a machine read a member alike or a run says     *)
(* where they part. The rows of the table are written from it, and a test  *)
(* of the generator holds them to it                                       *)
(* (the_json_object_laws_read_every_case_of_the_shared_table). Over every  *)
(* three objects of the table, holding the members is a partial order with *)
(* the object of no member below every other.                              *)
(*                                                                         *)
(* Values.tla takes no part as a parameter, so each part is a constant of  *)
(* this module, TRUE in what Values.tla formalises and FALSE in the defect *)
(* a run of this module puts in its place:                                 *)
(*   NullPresent     a member that is JSON null is there, else it is read  *)
(*                   as no member                                          *)
(*   TextsCompared   a member asked for is held where its text is the      *)
(*                   same, else where a member of its name is              *)
(*   EveryMember     every member asked for is held, else some one is      *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    NullPresent,
    \* @type: Bool;
    TextsCompared,
    \* @type: Bool;
    EveryMember

VARIABLES
    \* @type: Seq(Int) -> Seq(Int);
    a,
    \* @type: Seq(Int) -> Seq(Int);
    b,
    \* @type: Seq(Int) -> Seq(Int);
    c

vars == <<a, b, c>>

\* Each case of the table: the two objects, what member() answers of each name
\* read of the first, and whether the first holds the members of the second.
\* @type: Seq({object: Seq(Int) -> Seq(Int), part: Seq(Int) -> Seq(Int), members: Seq(<<Seq(Int), Absent(UNIT) | Present(Seq(Int))>>), contains: Bool});
Cases == <<
    \* an empty part is held by an empty object
    [object |-> JsonObjectOf(<<>>),
     part |-> JsonObjectOf(<<>>),
     members |-> <<<<<<100, 117, 101>>, Absent>>>>,
     contains |-> TRUE],
    \* an empty part is held by every object
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<49>>)>>>>,
     contains |-> TRUE],
    \* an empty object holds no member
    [object |-> JsonObjectOf(<<>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<49>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Absent>>>>,
     contains |-> FALSE],
    \* a member that is null is held by one that is
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<110, 117, 108, 108>>)>>>>,
     contains |-> TRUE],
    \* no member is no member that is null
    [object |-> JsonObjectOf(<<>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Absent>>>>,
     contains |-> FALSE],
    \* a member that is null is none that is a value
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<48>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<110, 117, 108, 108>>)>>>>,
     contains |-> FALSE],
    \* JSON null is not the text "null"
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<34, 110, 117, 108, 108, 34>>>>>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<110, 117, 108, 108>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<34, 110, 117, 108, 108, 34>>)>>>>,
     contains |-> FALSE],
    \* one member of several
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<34, 50, 48, 50, 55, 45, 48, 49, 45, 48, 49, 34>>>>, <<<<115, 116, 97, 116, 101>>, <<34, 111, 112, 101, 110, 34>>>>>>),
     part |-> JsonObjectOf(<<<<<<115, 116, 97, 116, 101>>, <<34, 111, 112, 101, 110, 34>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<34, 50, 48, 50, 55, 45, 48, 49, 45, 48, 49, 34>>)>>, <<<<115, 116, 97, 116, 101>>, Present(<<34, 111, 112, 101, 110, 34>>)>>, <<<<119, 104, 111>>, Absent>>>>,
     contains |-> TRUE],
    \* one member of several with another value
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<34, 50, 48, 50, 55, 45, 48, 49, 45, 48, 49, 34>>>>, <<<<115, 116, 97, 116, 101>>, <<34, 111, 112, 101, 110, 34>>>>>>),
     part |-> JsonObjectOf(<<<<<<115, 116, 97, 116, 101>>, <<34, 100, 111, 110, 101, 34>>>>>>),
     members |-> <<<<<<115, 116, 97, 116, 101>>, Present(<<34, 111, 112, 101, 110, 34>>)>>>>,
     contains |-> FALSE],
    \* members in another order
    [object |-> JsonObjectOf(<<<<<<97>>, <<49>>>>, <<<<98>>, <<50>>>>, <<<<99>>, <<51>>>>>>),
     part |-> JsonObjectOf(<<<<<<98>>, <<50>>>>, <<<<99>>, <<51>>>>>>),
     members |-> <<<<<<97>>, Present(<<49>>)>>, <<<<98>>, Present(<<50>>)>>, <<<<99>>, Present(<<51>>)>>>>,
     contains |-> TRUE],
    \* one of two members asked is not there
    [object |-> JsonObjectOf(<<<<<<97>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<97>>, <<49>>>>, <<<<98>>, <<50>>>>>>),
     members |-> <<<<<<97>>, Present(<<49>>)>>, <<<<98>>, Absent>>>>,
     contains |-> FALSE],
    \* the member asked is before the first
    [object |-> JsonObjectOf(<<<<<<98>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<97>>, <<49>>>>>>),
     members |-> <<<<<<97>>, Absent>>, <<<<98>>, Present(<<49>>)>>>>,
     contains |-> FALSE],
    \* the member asked is after the last
    [object |-> JsonObjectOf(<<<<<<97>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<98>>, <<49>>>>>>),
     members |-> <<<<<<97>>, Present(<<49>>)>>, <<<<98>>, Absent>>>>,
     contains |-> FALSE],
    \* an object inside is compared whole, its members in any order
    [object |-> JsonObjectOf(<<<<<<119, 104, 111>>, <<123, 34, 97, 34, 58, 49, 44, 34, 98, 34, 58, 50, 125>>>>>>),
     part |-> JsonObjectOf(<<<<<<119, 104, 111>>, <<123, 34, 97, 34, 58, 49, 44, 34, 98, 34, 58, 50, 125>>>>>>),
     members |-> <<<<<<119, 104, 111>>, Present(<<123, 34, 97, 34, 58, 49, 44, 34, 98, 34, 58, 50, 125>>)>>>>,
     contains |-> TRUE],
    \* an object inside is not held by a part of it
    [object |-> JsonObjectOf(<<<<<<119, 104, 111>>, <<123, 34, 97, 34, 58, 49, 44, 34, 98, 34, 58, 50, 125>>>>>>),
     part |-> JsonObjectOf(<<<<<<119, 104, 111>>, <<123, 34, 97, 34, 58, 49, 125>>>>>>),
     members |-> <<<<<<119, 104, 111>>, Present(<<123, 34, 97, 34, 58, 49, 44, 34, 98, 34, 58, 50, 125>>)>>>>,
     contains |-> FALSE],
    \* a member of an object inside is no member of the first level
    [object |-> JsonObjectOf(<<<<<<119, 104, 111>>, <<123, 34, 100, 117, 101, 34, 58, 49, 125>>>>>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<49>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Absent>>, <<<<119, 104, 111>>, Present(<<123, 34, 100, 117, 101, 34, 58, 49, 125>>)>>>>,
     contains |-> FALSE],
    \* a list is compared whole, in its order
    [object |-> JsonObjectOf(<<<<<<116, 97, 103, 115>>, <<91, 49, 44, 50, 93>>>>>>),
     part |-> JsonObjectOf(<<<<<<116, 97, 103, 115>>, <<91, 50, 44, 49, 93>>>>>>),
     members |-> <<<<<<116, 97, 103, 115>>, Present(<<91, 49, 44, 50, 93>>)>>>>,
     contains |-> FALSE],
    \* a list is not held by a part of it
    [object |-> JsonObjectOf(<<<<<<116, 97, 103, 115>>, <<91, 49, 44, 50, 93>>>>>>),
     part |-> JsonObjectOf(<<<<<<116, 97, 103, 115>>, <<91, 49, 93>>>>>>),
     members |-> <<<<<<116, 97, 103, 115>>, Present(<<91, 49, 44, 50, 93>>)>>>>,
     contains |-> FALSE],
    \* one number spelled two ways
    [object |-> JsonObjectOf(<<<<<<99, 111, 117, 110, 116>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<99, 111, 117, 110, 116>>, <<49>>>>>>),
     members |-> <<<<<<99, 111, 117, 110, 116>>, Present(<<49>>)>>>>,
     contains |-> TRUE],
    \* two numbers one double holds
    [object |-> JsonObjectOf(<<<<<<99, 111, 117, 110, 116>>, <<57, 48, 48, 55, 49, 57, 57, 50, 53, 52, 55, 52, 48, 57, 57, 51>>>>>>),
     part |-> JsonObjectOf(<<<<<<99, 111, 117, 110, 116>>, <<57, 48, 48, 55, 49, 57, 57, 50, 53, 52, 55, 52, 48, 57, 57, 50>>>>>>),
     members |-> <<<<<<99, 111, 117, 110, 116>>, Present(<<57, 48, 48, 55, 49, 57, 57, 50, 53, 52, 55, 52, 48, 57, 57, 51>>)>>>>,
     contains |-> FALSE],
    \* a name spelled with an escape
    [object |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<100, 117, 101>>, <<49>>>>>>),
     members |-> <<<<<<100, 117, 101>>, Present(<<49>>)>>>>,
     contains |-> TRUE],
    \* a name past U+FFFF after one before it
    [object |-> JsonObjectOf(<<<<<<65374>>, <<50>>>>, <<<<128512>>, <<49>>>>>>),
     part |-> JsonObjectOf(<<<<<<65374>>, <<50>>>>>>),
     members |-> <<<<<<65374>>, Present(<<50>>)>>, <<<<128512>>, Present(<<49>>)>>>>,
     contains |-> TRUE]
>>

\* The objects of the table.
\* @type: Set(Seq(Int) -> Seq(Int));
Objects ==
    {Cases[i].object : i \in DOMAIN Cases} \cup {Cases[i].part : i \in DOMAIN Cases}

Init == a \in Objects /\ b \in Objects /\ c \in Objects

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* The text of the member that is JSON null.
\* @type: Seq(Int);
Null == <<110, 117, 108, 108>>

\* The member of the name as this run reads it: JsonMember, or the defect a
\* part taken out puts in its place.
\* @type: (Seq(Int) -> Seq(Int), Seq(Int)) => (Absent(UNIT) | Present(Seq(Int)));
Read(v, name) ==
    IF ~NullPresent /\ name \in DOMAIN v /\ v[name] = Null THEN Absent
    ELSE JsonMember(v, name)

\* Whether v holds the members of part as this run reads it: JsonContains, or
\* the defect a part taken out puts in its place.
\* @type: (Seq(Int) -> Seq(Int), Seq(Int) -> Seq(Int)) => Bool;
Holds(v, part) ==
    IF ~TextsCompared THEN DOMAIN part \subseteq DOMAIN v
    ELSE IF ~EveryMember
        THEN \/ DOMAIN part = {}
             \/ \E name \in DOMAIN part : JsonContains(v, [asked \in {name} |-> part[asked]])
    ELSE JsonContains(v, part)

\* Whether two answers of member() are one: both absent, or both present with
\* one text.
\* @type: (Absent(UNIT) | Present(Seq(Int)), Absent(UNIT) | Present(Seq(Int))) => Bool;
Same(l, r) ==
    /\ IsPresent(l) = IsPresent(r)
    /\ IsPresent(l) => VariantGetUnsafe("Present", l) = VariantGetUnsafe("Present", r)

\* Each case answers as the table says. The cases are no part of the state, so
\* they are read where the three objects are one, which is once an object.
MembersAsTheTable ==
    (a = b /\ b = c) =>
        \A i \in DOMAIN Cases :
            \A m \in DOMAIN Cases[i].members :
                Same(Read(Cases[i].object, Cases[i].members[m][1]), Cases[i].members[m][2])

ContainsAsTheTable ==
    (a = b /\ b = c) =>
        \A i \in DOMAIN Cases : Holds(Cases[i].object, Cases[i].part) = Cases[i].contains

\* Holding the members is a partial order of the objects, and the object of no
\* member is below every other.
HoldingIsAnOrder ==
    /\ Holds(a, a)
    /\ (Holds(a, b) /\ Holds(b, a)) => a = b
    /\ (Holds(a, b) /\ Holds(b, c)) => Holds(a, c)
    /\ Holds(a, JsonObjectOf(<<>>))

\* An object holds the members of another exactly where member() reads each of
\* them alike of the two.
HeldIsReadAlike ==
    Holds(a, b) <=> \A name \in DOMAIN b : Same(Read(a, name), Read(b, name))

=============================================================================
