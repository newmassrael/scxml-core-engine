---- MODULE SessionTrace ----
(* The map of an event run of several parties onto Latch read as one party's  *)
(* session (docs/adr/0211, D11). The manifest names project: the run is       *)
(* judged once for each party its events name, Self given that party, and     *)
(* every event is in every reading: this map says an event of another party,  *)
(* or of none, is no step of this one's session.                              *)
EXTENDS Latch

\* The party a reading is of, which the judge gives (the manifest's
\* project.constant).
CONSTANT Self

\* The one party of the model, which SessionTrace.cfg substitutes.
Only == {Self}

Mine(e) ==
    /\ "who" \in DOMAIN e
    /\ e.who = Self

SessionStep(e) ==
    \/ /\ Mine(e)
       /\ e.event = "open"
       /\ Open(Self)
    \/ /\ Mine(e)
       /\ e.event = "leave"
       /\ Closed(Self)
    \/ /\ Mine(e)
       /\ e.event \notin {"open", "leave"}
       /\ UNCHANGED session
    \/ /\ ~Mine(e)
       /\ UNCHANGED session

\* A leave is the asking and the closing; the run records the closing.
SessionHidden(e) ==
    /\ Mine(e)
    /\ e.event = "leave"
    /\ AskClose(Self)
====
