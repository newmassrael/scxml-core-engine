---- MODULE W3CTest388 ----
\* The document resources/388/test388.scxml checked against AppendixD (docs/adr/0115,
\* D7), written by `sce-codegen model`: regenerate it, never edit it. The
\* module W3CTest388Flat holds the document's tables and AppendixD
\* evaluated over them (docs/adr/0156, D17); this one derives what the
\* semantics reads beside the tables, instantiates it over them as the
\* reference and as the promise, and checks that each step of the flat
\* module is the reference's (Refines).
EXTENDS W3CTest388Flat

\* @type: $structure;
DocStructure == StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)

\* Appendix D's Guard and Execute, which read the configuration as a set,
\* over the document's, which read it as the flat module holds it.
\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, [s \in FlatStates |-> s \in conf])

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf) ==
    DocExecute(block, data, event, [s \in FlatStates |-> s \in conf])

\* Appendix D over the tables (docs/adr/0156, D17): the reference each step
\* of the flat module is checked against.
Ref == INSTANCE AppendixD WITH
    States <- DocStates,
    Kind <- DocKind,
    Parent <- DocParent,
    DocumentOrder <- DocOrder,
    HistoryType <- DocHistoryType,
    Transitions <- DocTransitions,
    OnEntry <- DocOnEntry,
    OnExit <- DocOnExit,
    Data0 <- DocData0,
    BindData <- DocBindData,
    EventName <- DocEventName,
    NoEvent <- DocNoEvent,
    Done <- DocDone,
    Structure <- DocStructure,
    Guard <- RefGuard,
    Execute <- RefExecute

ASSUME Ref!TablesHold

\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
DocGuard(cond, data, event, conf) ==
    CASE cond = "Var1 == 1" -> Holds(data.Var1 = 1)
      [] cond = "Var1 == 2" -> Holds(data.Var1 = 2)
      [] cond = "Var1 == 3" -> Holds(data.Var1 = 3)
      [] OTHER -> Holds(FALSE)

\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
DocExecute(block, data, event, conf) ==
    CASE block = "states.s0.transitions[0]" -> Effect(data, <<>>, <<>>, <<Variant("Ev_timeout", UNIT)>>, <<>>)
      [] block = "onentry s0" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)
      [] block = "onentry s011" -> Effect(data, <<Variant("Ev_entering_2es011", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s012" -> Effect(data, <<Variant("Ev_entering_2es012", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s021" -> Effect(data, <<Variant("Ev_entering_2es021", UNIT)>>, <<>>, <<>>, <<>>)
      [] block = "onentry s022" -> Effect(data, <<Variant("Ev_entering_2es022", UNIT)>>, <<>>, <<>>, <<>>)
      [] OTHER -> Unchanged(data)

\* Appendix D over the tables (docs/adr/0156, D17).
INSTANCE AppendixD WITH
    Guard <- DocGuard,
    Execute <- DocExecute

\* The test's verdict: the session never ends in fail, and it ends in pass.
NeverFails == outcome # "fail"
Passes == <>(outcome = "pass")

\* Appendix D with every part in, over the same tables: what each part taken
\* out must break, beside the invariant it names.
Promise == INSTANCE AppendixD WITH
    Guard <- DocGuard,
    Execute <- DocExecute,
    ExitOrder <- TRUE,
    EntryOrder <- TRUE,
    RemoveConflicts <- TRUE,
    EnterAncestors <- TRUE,
    FillParallel <- TRUE,
    RecordHistory <- TRUE,
    DeepHistory <- TRUE,
    DoneCompound <- TRUE,
    DoneParallel <- TRUE,
    RunToCompletion <- TRUE,
    ExitOneByOne <- TRUE,
    BoundInBytes <- TRUE,
    AdditionChecked <- TRUE,
    TruncatedQuotient <- TRUE,
    PutInPlace <- TRUE,
    WalkInPutOrder <- TRUE,
    FailureEndsBlock <- TRUE
Refines == Promise!Spec
====
