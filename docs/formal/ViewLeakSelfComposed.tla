---- MODULE ViewLeakSelfComposed ----
\* The self-composition of the document sce-build/tests/fixtures/formal_properties/view_leak.scxml (docs/adr/0151, D7
\* and D10), written by `sce-codegen model --self-composed`: regenerate it,
\* never edit it. Two copies of the machine take the same events from
\* outside, and when both are settled one copy's data alone changes by a
\* removal that leaves what a statement holds fixed as it is; a statement
\* holds where both are quiet (settled, or ended).
\* sce-semantics-sha256: d503c005f533b8921288bab41343d2da8e00e3e62859e77a3e773987842be29a
EXTENDS ViewLeak, View

VARIABLES
    \* the second copy of each variable of the machine
    active2, recorded2, datamodel2, internalQueue2, externalQueue2, delayed2, currentEvent2, phase2, told2, arrived2, outcome2, invoking2, services2, awaited2,
    \* the viewer a statement of a view is of, chosen once
    viewer,
    \* the sends out of the session each copy told since the last arrival
    sent1,
    sent2

\* The second copy of the machine.
Two == INSTANCE ViewLeak WITH
    active <- active2,
    recorded <- recorded2,
    datamodel <- datamodel2,
    internalQueue <- internalQueue2,
    externalQueue <- externalQueue2,
    delayed <- delayed2,
    currentEvent <- currentEvent2,
    phase <- phase2,
    told <- told2,
    arrived <- arrived2,
    outcome <- outcome2,
    invoking <- invoking2,
    services <- services2,
    awaited <- awaited2

vars2 == <<active2, recorded2, datamodel2, internalQueue2, externalQueue2, delayed2, currentEvent2, phase2, told2, arrived2, outcome2, invoking2, services2, awaited2>>
scvars == <<vars, vars2, viewer, sent1, sent2>>

\* The plan of the view the variable desk holds (docs/adr/0151, D7).
\* The tuples of Access.tuples, each by the six fields of a relation tuple.
View_desk_Access_Tuples(d) == [i \in DOMAIN d.tuples |->
    [ot |-> VwText(d.tuples[i].object_type), oid |-> VwInt(d.tuples[i].object_id), rel |-> VwText(d.tuples[i].relation), st |-> VwText(d.tuples[i].subject_type), sid |-> VwInt(d.tuples[i].subject_id), sr |-> VwText(d.tuples[i].subject_relation)]]
RECURSIVE View_desk_Access_Stratum1(_, _)
View_desk_Access_Stratum1(ts, r) ==
    LET next == [k \in DOMAIN r |->
        CASE k = <<VwText(<< 112, 114, 111, 106, 101, 99, 116 >>), VwText(<< 118, 105, 101, 119, 101, 114 >>)>> -> (VwDirect(ts, r, VwText(<< 112, 114, 111, 106, 101, 99, 116 >>), k[2], {}))
          [] OTHER -> r[k]]
    IN IF next = r THEN r ELSE View_desk_Access_Stratum1(ts, next)
\* What the rules of Access derive (docs/adr/0151, D5).
View_desk_Access_Derived(d) == LET ts == View_desk_Access_Tuples(d) IN View_desk_Access_Stratum1(ts, [k \in {<<VwText(<< 112, 114, 111, 106, 101, 99, 116 >>), VwText(<< 118, 105, 101, 119, 101, 114 >>)>>} |-> {}])

\* The rows of the table tasks as the evaluator's input holds them.
View_desk_Rows0(d) == [i \in DOMAIN d.tasks |-> VwRecord(<< <<"key", VwInt(d.tasks[i][1])>>, <<"row", VwRecord(<< <<"project", VwInt(d.tasks[i][2].project)>> >>)>> >>)]
View_desk_0(d, v) ==
    LET rows == View_desk_Rows0(d) IN [i \in DOMAIN rows |-> [n \in {"t"} |-> rows[i]]]

View_desk_1(d, v) ==
    LET rows == View_desk_0(d, v) IN [k \in DOMAIN rows |-> VwWithViewer(rows[k], v)]

\* The rows of the table projects as the evaluator's input holds them.
View_desk_Rows1(d) == [i \in DOMAIN d.projects |-> VwRecord(<< <<"key", VwInt(d.projects[i][1])>>, <<"row", VwRecord(<< <<"title", VwText(d.projects[i][2].title)>> >>)>> >>)]
View_desk_Visible1(der, v, read) ==
    LET own == [n \in {"key", "row"} |-> VwField(read, n)]
    IN ~VwPresent(read) \/ VwStands(der, VwText(<< 112, 101, 114, 115, 111, 110 >>), v, VwText(<< 112, 114, 111, 106, 101, 99, 116 >>), VwName(own, << "key" >>), VwText(<< 118, 105, 101, 119, 101, 114 >>))

View_desk_2(d, v) ==
    LET rows == View_desk_Rows1(d) IN [i \in DOMAIN rows |-> [n \in {"p"} |-> rows[i]]]

View_desk_3(d, v) ==
    LET rows == View_desk_2(d, v)
        der == View_desk_Access_Derived(d)
    IN VwFlat([k \in DOMAIN rows |->
        IF View_desk_Visible1(der, v, VwAt(rows[k], "p")) THEN <<VwWithViewer(rows[k], v)>> ELSE <<>>])

View_desk_On4(row) == VwHolds(VwEq(VwName(row, << "p", "key" >>), VwName(row, << "t", "row", "project" >>)))
View_desk_4(d, v) ==
    IF FilterFirst
    THEN VwJoin(View_desk_1(d, v),
        IF TRUE /\ JoinOnViewers THEN View_desk_3(d, v)
        ELSE VwFlat([k \in DOMAIN VwViewerOrder |-> View_desk_3(d, VwViewerOrder[k])]),
        TRUE, {"p"}, View_desk_On4)
    ELSE LET rows == VwJoin(View_desk_1(d, v), View_desk_2(d, v), TRUE, {"p"}, View_desk_On4)
        der == View_desk_Access_Derived(d)
    IN VwFlat([k \in DOMAIN rows |->
        IF View_desk_Visible1(der, v, VwAt(rows[k], "p")) THEN <<VwWithViewer(rows[k], v)>> ELSE <<>>])

View_desk_Fields5(row) == VwPut(VwPut(VwCarried(row), "task", VwName(row, << "t", "key" >>)), "project", VwName(row, << "p", "row", "title" >>))
View_desk_5(d, v) ==
    VwSelect(View_desk_4(d, v), View_desk_Fields5)

View_desk_Keys6(row) == << VwName(row, << "_viewer" >>), VwName(row, << "task" >>) >>
View_desk_6(d, v) ==
    VwOrdered(View_desk_5(d, v), View_desk_Keys6, << <<FALSE, TRUE>>, <<FALSE, TRUE>> >>)

View_desk_7(d, v) ==
    VwFirst(View_desk_6(d, v), 1)

View_desk_Result(row) == VwRecord(<< <<"task", VwAt(row, "task")>>, <<"project", VwAt(row, "project")>> >>)
\* The value of view_desk_tasks for the viewer v over the data d.
View_desk(d, v) == VwCut(View_desk_6(d, v), 1, View_desk_Result)

\* What the viewer v may read of the tables over the data d (docs/adr/0151,
\* D7's Vis): the rows of each filtered table it may read, and the objects
\* it stands in each relation a filter names to.
View_desk_Vis(d, v) == << LET rows == View_desk_Rows1(d) der == View_desk_Access_Derived(d)
        IN VwFlat([k \in DOMAIN rows |-> IF View_desk_Visible1(der, v, rows[k]) THEN <<rows[k]>> ELSE <<>>]), VwStoodIn(View_desk_Access_Derived(d), VwText(<< 112, 101, 114, 115, 111, 110 >>), v, VwText(<< 112, 114, 111, 106, 101, 99, 116 >>), VwText(<< 118, 105, 101, 119, 101, 114 >>)) >>

\* The data after each removal of a row the viewer v may not read, or of a
\* relation tuple whose removal leaves what it may read as it is: a change
\* outside the viewer's relations (docs/adr/0151, D7).
View_desk_Hidden(d, v) ==
    {[d EXCEPT !.projects = VwRemoveAt(d.projects, k)] :
        k \in {k \in DOMAIN d.projects : ~View_desk_Visible1(View_desk_Access_Derived(d), v, View_desk_Rows1(d)[k])}}
    \cup {[d EXCEPT !.tuples = VwRemoveAt(d.tuples, k)] :
        k \in {k \in DOMAIN d.tuples :
            View_desk_Vis([d EXCEPT !.tuples = VwRemoveAt(d.tuples, k)], v) = View_desk_Vis(d, v)}}


\* The data after the removal of any one row of a table a view with a viewer
\* reads through a filter of relations (docs/adr/0151, D10).
ViewFilteredRemoved(d) ==
    {[d EXCEPT !.projects = VwRemoveAt(d.projects, k)] : k \in DOMAIN d.projects}

\* What the machine publishes of its data: each variable it declares
\* sce:direction="out" and each bound to a table a view declares public
\* (docs/adr/0151, D10).
ViewPublished(d) == << d.seen, d.tasks >>

\* The sends out of the session the step that left t told (docs/adr/0214, D4).
SentBy(t) ==
    {VariantGetUnsafe("Send", t.called[i]) :
        i \in {j \in DOMAIN t.called : VariantTag(t.called[j]) = "Send"}}

\* Each copy is quiet: settled, or its session ended.
Quiet == (Settled \/ phase = "end") /\ (Two!Settled \/ phase2 = "end")

SCInit == Init /\ Two!Init /\ viewer \in Viewers /\ sent1 = {} /\ sent2 = {}

\* A step of the first copy, the second as it is.
FirstStep ==
    /\ Step
    /\ sent1' = sent1 \cup SentBy(told')
    /\ UNCHANGED <<vars2, viewer, sent2>>

\* A step of the second copy, the first as it is.
SecondStep ==
    /\ Two!Step
    /\ sent2' = sent2 \cup SentBy(told2')
    /\ UNCHANGED <<vars, viewer, sent1>>

\* One event from outside comes to both copies at once.
BothArrive ==
    /\ Quiet
    /\ \E e \in Outside : Arrive(e) /\ Two!Arrive(e)
    /\ sent1' = {}
    /\ sent2' = {}
    /\ UNCHANGED viewer

\* The first copy's data alone becomes one of changed.
FirstChanged(changed) ==
    /\ Quiet
    /\ datamodel' \in changed
    /\ UNCHANGED <<active, recorded, internalQueue, externalQueue, delayed, currentEvent, phase, told, arrived, outcome, invoking, services, awaited, vars2, viewer, sent1, sent2>>

\* The second copy's data alone becomes one of changed.
SecondChanged(changed) ==
    /\ Quiet
    /\ datamodel2' \in changed
    /\ UNCHANGED <<vars, active2, recorded2, internalQueue2, externalQueue2, delayed2, currentEvent2, phase2, told2, arrived2, outcome2, invoking2, services2, awaited2, viewer, sent1, sent2>>

SCNext == FirstStep \/ SecondStep \/ BothArrive

\* Neither copy passes a queue's capacity.
SelfComposedNoOverflow == NoOverflow /\ Two!NoOverflow

\* docs/adr/0151, D7: the viewer's value of the view desk is the same in
\* both copies where what it may read of the tables is.
ViewSpec_desk ==
    SCInit /\ [][SCNext \/ FirstChanged(View_desk_Hidden(datamodel, viewer))
        \/ SecondChanged(View_desk_Hidden(datamodel2, viewer))]_scvars

ViewNoninterference_desk ==
    Quiet /\ View_desk_Vis(datamodel, viewer) = View_desk_Vis(datamodel2, viewer)
        => View_desk(datamodel, viewer) = View_desk(datamodel2, viewer)

\* docs/adr/0151, D10: what the machine publishes, the sends it told since
\* the last arrival, and whether it ended are the same in both copies.
MachineSpec ==
    SCInit /\ [][SCNext \/ FirstChanged(ViewFilteredRemoved(datamodel))
        \/ SecondChanged(ViewFilteredRemoved(datamodel2))]_scvars

MachineNoninterference ==
    Quiet => /\ ViewPublished(datamodel) = ViewPublished(datamodel2)
             /\ sent1 = sent2
             /\ (phase = "end") = (phase2 = "end")

====
