---------------------------- MODULE LinkChannel ----------------------------
(***************************************************************************)
(* The promise of a link's transmit side (docs/adr/0111, D3 and D4; the    *)
(* connector of docs/adr/0115, D7): what a machine that sends through link *)
(* instances may rely on, never how the link is built.                     *)
(*                                                                         *)
(* An instance holds at most one open batch per stage, in a slot it lends  *)
(* from a transmit pool the instances share. The machine opens a batch     *)
(* (its envelope is one unit), appends messages of one unit while the      *)
(* batch stays within the instance's frame limit, and arms it; the driver  *)
(* takes armed batches in strict priority of their stage, the lower stage  *)
(* first, and in arming order within a stage, and gives each slot back     *)
(* when the medium is done with it. An operation that answers anything but *)
(* ok changes nothing, so it is no step here, save pool-exhausted, which   *)
(* asks for the instance's tx-room once a slot returns. The machine lowers *)
(* the frame limit and never raises it. It asks a close, after what it     *)
(* armed has been taken or at once with what it armed discarded; the host  *)
(* ends an instance by saying so (HostClose), its peer's loss or its own   *)
(* decision, and completes the machine's ask. Either end posts the         *)
(* instance's closed record, its reason and how many armed slots it        *)
(* returned unsent, as the instance's last event. A host value dropped     *)
(* without its end ends the instance too, marked dropped (HostDrop).       *)
(*                                                                         *)
(* An instance enters the machine's link table in one of two ways (D1):    *)
(* the host opens it on its own and posts its opened record (HostOpen), or *)
(* a dial the machine started completes (CompleteDial). A dial is a        *)
(* host-run invocation: the machine starts it, and it ends once, completed *)
(* by the host with an instance, failed with a dial_failed record (a table *)
(* that has no room is one: resources), taken by its deadline, or          *)
(* cancelled by the machine leaving its state. The completion is the one   *)
(* step that adds an instance for a dial, its done.invoke the instance's   *)
(* first event; a completion the token check refuses (after the dial       *)
(* ended, or a second one) adds nothing, so it is no step here. A link may *)
(* name the listeners its host accepts instances on (D1, as amended        *)
(* 2026-12-08): the host accepts an instance of such a link on one of them *)
(* (HostAccept), and the listener is part of the instance from then on, as *)
(* its handle is; an instance a dial added came in on none. A handle       *)
(* event no transition takes (Unclaim) closes its instance as unclaimed.   *)
(* A restore (the restart fault of docs/adr/0115, D4) closes every open    *)
(* instance as restored, its pool a new one, and a dial running at the     *)
(* save goes on running, restarted.                                        *)
(*                                                                         *)
(* The receive side (D2): the host hands on each frame of an instance it   *)
(* received (Deliver), decoded to a row, or refused, a row's codec having  *)
(* refused its value or no row holding for the frame. The engine posts it  *)
(* while the instance is in the table and discards it once the instance's  *)
(* handle is gone, so no row of an instance follows its closed record. A   *)
(* refusal leaves its instance open, save where the link frames a stream   *)
(* by its framer's header and a header can be refused (RefusalKeepsOpen    *)
(* FALSE, a fact of the link and no promise): a refused header loses where *)
(* the stream's frames start, its refusal says the instance closes, the    *)
(* link reads nothing more of the stream (LostStops), and the host ends    *)
(* the instance by its close. A refusal of such a link that keeps the      *)
(* boundary (a row's codec, no row, an oversize frame) leaves it open.     *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   HostEndsExplicitly: the host ends every instance by an explicit       *)
(*     close; a value of SCE's dropped without one is the host's           *)
(*     violation of its contract (docs/adr/0115, D6), and a run whose      *)
(*     trace reports one is refused, since no behaviour here has it.       *)
(*   LiveSpec: the driver takes what is armed, the medium completes what   *)
(*     the driver took, and the host completes a close the machine asked.  *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS N,                  \* the instances, 1..N
          S,                  \* the stages each declares, 0..S-1
          C,                  \* the slots of the transmit pool they share
          L,                  \* the frame limit an instance opens with
          B,                  \* the batches an instance opens in a behaviour
          StrictTake,         \* the driver takes the lowest stage first
          OnlyLower,          \* <sce:link-limit> only lowers
          ReturnOnClose,      \* an end gives back every slot the instance lent
          QuietAfterEnd,      \* nothing of an instance follows its closed
          D,                  \* the dials the machine starts, 1..D
          R,                  \* the restores a behaviour holds
          TokenCheck,         \* a completion is taken only while its dial runs
          UnclaimedCloses,    \* a handle event no transition takes closes it
          RestoreCloses,      \* a restore closes every instance open at the save
          HostEndsExplicitly, \* the host's assumption, above
          P,                  \* the listeners the machine's links name, 1..P
          DialNamesNone,      \* an instance a dial adds came in on no listener
          F,                  \* the frames the host hands on of each instance
          DiscardStale,       \* a frame of an instance no longer held is discarded
          RefusalKeepsOpen,   \* the link's every refusal leaves its instance open
          LostStops           \* a stream that lost its boundary hands on nothing more

Instances == 1..N
Stages == 0..(S - 1)
Dials == 1..D
Listeners == 1..P
DialEnds == {"done", "failed", "expired", "cancelled"}
Causes == {"peer", "host"}
Asks == {"asked", "discarded"}
Heard == {"row", "refused"}
\* What the host hands on of a frame: a row, a refusal that keeps where the
\* stream's frames start, and, of a link whose header can be refused, the
\* refusal of a header, which loses it ("lost").
Refusals == IF RefusalKeepsOpen THEN {"refused"} ELSE {"refused", "lost"}
Handed == {"row"} \cup Refusals

Closed(r, u) == [kind |-> "closed", reason |-> r, unsent |-> u]
Room == [kind |-> "tx-room", reason |-> "none", unsent |-> 0]
\* The event that makes an instance's handle known: done (a dial's
\* done.invoke) or opened (the host's own open).
Handle(k) == [kind |-> k, reason |-> "none", unsent |-> 0]
\* A frame handed on: the event of its row, or the instance's refusal; the
\* refusal of a header that lost the stream's boundary says it closes.
Delivered(w) == [kind |-> IF w = "row" THEN "row" ELSE "refused",
                 reason |-> IF w = "lost" THEN "closes" ELSE "none",
                 unsent |-> 0]

VARIABLES inst,    \* each instance none (not in the table yet), open or closed
          asked,   \* the close the machine asked of it: none, asked, discarded
          lim,     \* its frame limit
          bid,     \* the batch open on each stage, 0 for none
          blen,    \* the units the open batch holds, its envelope among them
          armed,   \* the batches armed on each stage, in arming order
          made,    \* the batches it opened
          busy,    \* the slots the driver took of it and the medium holds
          free,    \* the free slots of the pool
          unsent,  \* the armed slots a discarding close returned
          last,    \* the batch the driver took last from each stage
          room,    \* an operation answered pool-exhausted since a slot returned
          posted,  \* the events posted for it, in order
          rose,    \* a frame limit rose
          broken,  \* a take broke the order of stages or of arming
          dial,    \* each dial idle, running or how it ended
          held,    \* each instance's handle: none, pending, claimed, unclaimed
          by,      \* the dial whose completion added each instance, 0 for none
          born,    \* the restores before each instance entered the table
          restores, \* the restores so far
          via,     \* the listener each instance came in on, 0 for none
          lost,    \* each instance's stream lost where its frames start
          heard    \* the frames the host handed on of each instance

dialVars == <<dial, held, by, born, restores, via>>
rxVars == <<lost, heard>>
vars == <<inst, asked, lim, bid, blen, armed, made, busy, free, unsent, last, room,
          posted, rose, broken, dial, held, by, born, restores, via, lost, heard>>

RECURSIVE SumOver(_, _)
SumOver(f, Xs) == IF Xs = {} THEN 0
                  ELSE LET x == CHOOSE x \in Xs : TRUE IN f[x] + SumOver(f, Xs \ {x})

Lent(i) == Cardinality({s \in Stages : bid[i][s] # 0})
Armed(i) == SumOver([s \in Stages |-> Len(armed[i][s])], Stages)
Held(i) == Lent(i) + Armed(i) + busy[i]

NoBatch == [s \in Stages |-> 0]
NoneArmed == [s \in Stages |-> <<>>]

Init == /\ inst = [i \in Instances |-> "none"]
        /\ asked = [i \in Instances |-> "none"]
        /\ lim = [i \in Instances |-> L]
        /\ bid = [i \in Instances |-> NoBatch]
        /\ blen = [i \in Instances |-> NoBatch]
        /\ armed = [i \in Instances |-> NoneArmed]
        /\ made = [i \in Instances |-> 0]
        /\ busy = [i \in Instances |-> 0]
        /\ free = C
        /\ unsent = [i \in Instances |-> 0]
        /\ last = [i \in Instances |-> NoBatch]
        /\ room = [i \in Instances |-> FALSE]
        /\ posted = [i \in Instances |-> <<>>]
        /\ rose = FALSE
        /\ broken = FALSE
        /\ dial = [d \in Dials |-> "idle"]
        /\ held = [i \in Instances |-> "none"]
        /\ by = [i \in Instances |-> 0]
        /\ born = [i \in Instances |-> 0]
        /\ restores = 0
        /\ via = [i \in Instances |-> 0]
        /\ lost = [i \in Instances |-> FALSE]
        /\ heard = [i \in Instances |-> 0]

\* The instances told of a slot's return: each that asked for room, and, while
\* nothing follows an end, is open, but the one that returns it by its end.
Told(but) == {j \in Instances : room[j] /\ j # but /\ (QuietAfterEnd => inst[j] = "open")}

\* A slot returned: tx-room is posted for each instance told.
TellRoom(but) == /\ posted' = [j \in Instances |->
                                 IF j \in Told(but) THEN Append(posted[j], Room) ELSE posted[j]]
                 /\ room' = [j \in Instances |-> IF j \in Told(but) THEN FALSE ELSE room[j]]

\* The machine may use an instance that is open, whose handle it took, and that
\* it has not asked to close.
Usable(i) == inst[i] = "open" /\ held[i] = "claimed" /\ asked[i] = "none"

\* <sce:link-open>: a free slot lent to stage s, its envelope encoded; with no
\* free slot, pool-exhausted, which asks for tx-room.
Open(i, s) ==
    /\ Usable(i) /\ bid[i][s] = 0 /\ made[i] < B
    /\ IF free > 0
       THEN /\ free' = free - 1
            /\ made' = [made EXCEPT ![i] = @ + 1]
            /\ bid' = [bid EXCEPT ![i][s] = made[i] + 1]
            /\ blen' = [blen EXCEPT ![i][s] = 1]
            /\ UNCHANGED room
       ELSE /\ room' = [room EXCEPT ![i] = TRUE]
            /\ UNCHANGED <<free, made, bid, blen>>
    /\ UNCHANGED <<inst, asked, lim, armed, busy, unsent, last, posted, rose, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* <sce:link-append>: one message more, within the frame limit; slot-full and
\* past-limit change nothing.
AppendMessage(i, s) ==
    /\ Usable(i) /\ bid[i][s] # 0 /\ blen[i][s] < lim[i]
    /\ blen' = [blen EXCEPT ![i][s] = @ + 1]
    /\ UNCHANGED <<inst, asked, lim, bid, armed, made, busy, free, unsent, last, room,
                   posted, rose, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* <sce:link-arm>: the open batch queued for the driver behind what its stage armed.
Arm(i, s) ==
    /\ Usable(i) /\ bid[i][s] # 0
    /\ armed' = [armed EXCEPT ![i][s] = Append(@, bid[i][s])]
    /\ bid' = [bid EXCEPT ![i][s] = 0]
    /\ blen' = [blen EXCEPT ![i][s] = 0]
    /\ UNCHANGED <<inst, asked, lim, made, busy, free, unsent, last, room, posted, rose, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* <sce:link-limit>: the frame limit lowered to n, no open batch longer than n.
LowerLimit(i, n) ==
    /\ Usable(i) /\ n \in 1..L
    /\ OnlyLower => n <= lim[i]
    /\ \A s \in Stages : blen[i][s] <= n
    /\ lim' = [lim EXCEPT ![i] = n]
    /\ rose' = (rose \/ n > lim[i])
    /\ UNCHANGED <<inst, asked, bid, blen, armed, made, busy, free, unsent, last, room,
                   posted, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* <sce:link-close>: the open batches are returned; discarded, what is armed too,
\* counted unsent, and no take follows.
MachineClose(i, how) ==
    /\ Usable(i) /\ how \in Asks
    /\ asked' = [asked EXCEPT ![i] = how]
    /\ bid' = [bid EXCEPT ![i] = NoBatch]
    /\ blen' = [blen EXCEPT ![i] = NoBatch]
    /\ IF how = "discarded"
       THEN /\ armed' = [armed EXCEPT ![i] = NoneArmed]
            /\ unsent' = [unsent EXCEPT ![i] = Armed(i)]
            /\ free' = free + (IF ReturnOnClose THEN Lent(i) + Armed(i) ELSE 0)
       ELSE /\ free' = free + (IF ReturnOnClose THEN Lent(i) ELSE 0)
            /\ UNCHANGED <<armed, unsent>>
    /\ IF Lent(i) + (IF how = "discarded" THEN Armed(i) ELSE 0) > 0
       THEN TellRoom(i)
       ELSE UNCHANGED <<posted, room>>
    /\ UNCHANGED <<inst, lim, made, busy, last, rose, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* The driver takes the head of a stage's armed batches: with StrictTake, of the
\* lowest stage that has one.
Take(i) ==
    /\ inst[i] = "open"
    /\ \E s \in Stages :
          /\ armed[i][s] # <<>>
          /\ StrictTake => \A t \in Stages : t < s => armed[i][t] = <<>>
          /\ armed' = [armed EXCEPT ![i][s] = Tail(@)]
          /\ busy' = [busy EXCEPT ![i] = @ + 1]
          /\ last' = [last EXCEPT ![i][s] = Head(armed[i][s])]
          /\ broken' = (broken \/ Head(armed[i][s]) <= last[i][s]
                               \/ \E t \in Stages : t < s /\ armed[i][t] # <<>>)
    /\ UNCHANGED <<inst, asked, lim, bid, blen, made, free, unsent, room, posted, rose>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* The medium is done with a slot the driver took: it returns to the pool.
Complete(i) ==
    /\ busy[i] > 0
    /\ busy' = [busy EXCEPT ![i] = @ - 1]
    /\ free' = free + 1
    /\ TellRoom(0)
    /\ UNCHANGED <<inst, asked, lim, bid, blen, armed, made, unsent, last, rose, broken>>
    /\ UNCHANGED dialVars
    /\ UNCHANGED rxVars

\* An end of instance i with reason r: what it lent is returned, what it armed
\* counted unsent, and its closed record posted.
EndWith(i, r) ==
    /\ inst' = [inst EXCEPT ![i] = "closed"]
    /\ armed' = [armed EXCEPT ![i] = NoneArmed]
    /\ bid' = [bid EXCEPT ![i] = NoBatch]
    /\ blen' = [blen EXCEPT ![i] = NoBatch]
    /\ free' = free + (IF ReturnOnClose THEN Lent(i) + Armed(i) ELSE 0)
    /\ unsent' = [unsent EXCEPT ![i] = 0]
    /\ posted' = [j \in Instances |->
                    IF j = i THEN Append(posted[i], Closed(r, unsent[i] + Armed(i)))
                    ELSE IF j \in Told(i) /\ Lent(i) + Armed(i) > 0
                         THEN Append(posted[j], Room) ELSE posted[j]]
    /\ room' = [j \in Instances |->
                  IF j = i THEN (IF QuietAfterEnd THEN FALSE ELSE room[i])
                  ELSE IF j \in Told(i) /\ Lent(i) + Armed(i) > 0 THEN FALSE ELSE room[j]]
    /\ UNCHANGED <<asked, lim, made, busy, last, rose, broken, dial, by, born, restores, via>>

\* The host ends instance i (docs/adr/0111, D3): its peer's loss or its own
\* decision, or the completion of the close the machine asked, whose reason it is.
HostClose(i, c) ==
    /\ inst[i] = "open" /\ c \in Causes
    /\ EndWith(i, IF asked[i] # "none" THEN asked[i] ELSE c)
    /\ UNCHANGED held
    /\ UNCHANGED rxVars

\* The host value dropped without its end: the end is made and marked dropped.
HostDrop(i) ==
    /\ ~HostEndsExplicitly /\ inst[i] = "open"
    /\ EndWith(i, "dropped")
    /\ UNCHANGED held
    /\ UNCHANGED rxVars

\* What the host owes a close the machine asked: once what it armed is taken,
\* or at once when it was discarded.
CompleteAsk(i) ==
    /\ asked[i] # "none"
    /\ asked[i] = "discarded" \/ Armed(i) = 0
    /\ \E c \in Causes : HostClose(i, c)

txVars == <<asked, lim, bid, blen, armed, made, busy, free, unsent, last, room, rose, broken>>

\* An instance enters the table, its handle event k its first event, posted
\* before any other of it, on listener l (0 for none), which it keeps.
Enter(i, k, d, l) ==
    /\ inst[i] = "none"
    /\ inst' = [inst EXCEPT ![i] = "open"]
    /\ posted' = [posted EXCEPT ![i] = <<Handle(k)>>]
    /\ held' = [held EXCEPT ![i] = "pending"]
    /\ by' = [by EXCEPT ![i] = d]
    /\ born' = [born EXCEPT ![i] = restores]
    /\ via' = [via EXCEPT ![i] = l]

\* The machine starts a dial: its invocation's start (docs/adr/0111, D1).
StartDial(d) ==
    /\ dial[d] = "idle"
    /\ dial' = [dial EXCEPT ![d] = "running"]
    /\ UNCHANGED <<inst, posted, held, by, born, restores, via>>
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* The host completes dial d with instance i. With TokenCheck only a running
\* dial takes it; a completion after the dial ended is handed back and is no
\* step. Without it, a late or a second completion adds an instance too. With
\* DialNamesNone the instance came in on no listener: the machine reached out
\* for it, and no host accepted it. Without it, it may name any.
CompleteDial(d, i) ==
    /\ dial[d] = "running" \/ (~TokenCheck /\ dial[d] \in DialEnds)
    /\ \E l \in (IF DialNamesNone THEN {0} ELSE {0} \cup Listeners) : Enter(i, "done", d, l)
    /\ dial' = [dial EXCEPT ![d] = IF @ = "running" THEN "done" ELSE @]
    /\ UNCHANGED restores
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* A dial ends with no instance: failed by the host with its dial_failed record
\* (a table with no room among the failures), taken by its deadline, or
\* cancelled by the machine leaving the invoking state.
EndDial(d, how) ==
    /\ dial[d] = "running" /\ how \in {"failed", "expired", "cancelled"}
    /\ dial' = [dial EXCEPT ![d] = how]
    /\ UNCHANGED <<inst, posted, held, by, born, restores, via>>
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* The host opens instance i, of a link that names no listener, on its own and
\* posts its opened record.
HostOpen(i) ==
    /\ Enter(i, "opened", 0, 0)
    /\ UNCHANGED <<dial, restores>>
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* The host accepts instance i, of a link that names its listeners, on listener
\* l, and posts its opened record, which carries the listener.
HostAccept(i, l) ==
    /\ l \in Listeners
    /\ Enter(i, "opened", 0, l)
    /\ UNCHANGED <<dial, restores>>
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* A macrostep takes the handle event of instance i.
Claim(i) ==
    /\ held[i] = "pending"
    /\ held' = [held EXCEPT ![i] = "claimed"]
    /\ UNCHANGED <<inst, posted, dial, by, born, restores, via>>
    /\ UNCHANGED txVars
    /\ UNCHANGED rxVars

\* No transition takes the handle event of instance i: the only copy of its
\* handle is discarded, and the instance closed as unclaimed, as a discarding
\* close would (it has armed nothing).
Unclaim(i) ==
    /\ held[i] = "pending" /\ inst[i] = "open"
    /\ held' = [held EXCEPT ![i] = "unclaimed"]
    /\ UNCHANGED rxVars
    /\ IF UnclaimedCloses
       THEN EndWith(i, "unclaimed")
       ELSE UNCHANGED <<inst, posted, dial, by, born, restores, via>> /\ UNCHANGED txVars

\* A restore of a saved state (the restart fault of docs/adr/0115, D4): no
\* instance survives its process, so each open at the save is closed as
\* restored, behind what the saved queue holds, and the pool is a new one; a
\* dial running at the save starts again, restarted, so it runs on.
Restore ==
    /\ restores < R
    /\ restores' = restores + 1
    /\ IF RestoreCloses
       THEN /\ inst' = [i \in Instances |-> IF inst[i] = "open" THEN "closed" ELSE inst[i]]
            /\ posted' = [i \in Instances |->
                            IF inst[i] = "open"
                            THEN Append(posted[i], Closed("restored", unsent[i] + Armed(i)))
                            ELSE posted[i]]
            /\ bid' = [i \in Instances |-> NoBatch]
            /\ blen' = [i \in Instances |-> NoBatch]
            /\ armed' = [i \in Instances |-> NoneArmed]
            /\ busy' = [i \in Instances |-> 0]
            /\ unsent' = [i \in Instances |-> 0]
            /\ room' = [i \in Instances |-> FALSE]
            /\ free' = C
       ELSE UNCHANGED <<inst, posted, bid, blen, armed, busy, unsent, room, free>>
    /\ UNCHANGED <<asked, lim, made, last, rose, broken, dial, held, by, born, via, lost, heard>>

\* The host hands on a frame of instance i it received, as its row's event or
\* as the instance's refusal (what). The engine posts it while the instance
\* is open; with DiscardStale, a frame of an instance whose handle is no
\* longer in the table is discarded, and without it, posted all the same. A
\* refusal leaves the instance open; one of a header refused ("lost", only
\* of a link without RefusalKeepsOpen) says it closes the instance and loses
\* where the stream's frames start, after which, with LostStops, the link
\* hands on nothing more of it. The instance stays in the table until the
\* host ends it (HostClose), as it ends any instance.
Deliver(i, what) ==
    /\ inst[i] # "none" /\ heard[i] < F /\ what \in Handed
    /\ LostStops => ~lost[i]
    /\ heard' = [heard EXCEPT ![i] = @ + 1]
    /\ lost' = [lost EXCEPT ![i] = @ \/ what = "lost"]
    /\ IF inst[i] = "open" \/ ~DiscardStale
       THEN posted' = [posted EXCEPT ![i] = Append(@, Delivered(what))]
       ELSE UNCHANGED posted
    /\ UNCHANGED <<inst, held, dial, by, born, restores, via>>
    /\ UNCHANGED txVars

Next == \/ Restore
        \/ \E d \in Dials :
              \/ StartDial(d)
              \/ \E how \in {"failed", "expired", "cancelled"} : EndDial(d, how)
              \/ \E i \in Instances : CompleteDial(d, i)
        \/ \E i \in Instances : HostOpen(i) \/ Claim(i) \/ Unclaim(i)
        \/ \E i \in Instances : \E l \in Listeners : HostAccept(i, l)
        \/ \E i \in Instances : \E w \in Handed : Deliver(i, w)
        \/ \E i \in Instances :
          \/ \E s \in Stages : Open(i, s) \/ AppendMessage(i, s) \/ Arm(i, s)
          \/ \E n \in 1..L : LowerLimit(i, n)
          \/ \E how \in Asks : MachineClose(i, how)
          \/ Take(i)
          \/ Complete(i)
          \/ \E c \in Causes : HostClose(i, c)
          \/ HostDrop(i)

Spec == Init /\ [][Next]_vars

LiveSpec == Spec /\ \A i \in Instances : /\ WF_vars(Take(i))
                                         /\ WF_vars(Complete(i))
                                         /\ WF_vars(CompleteAsk(i))

\* No slot is lost or held twice: every slot is free, lent to an open batch,
\* armed, or held by the medium.
PoolKept == free + SumOver([i \in Instances |-> Held(i)], Instances) = C

\* The driver takes the lowest stage first, and each stage in arming order.
TakeOrder == ~broken

\* A frame limit only falls.
LimitNeverRises == ~rose

\* An instance's handle event is its first event and its closed record its
\* last, and an instance is closed exactly when its record was posted.
EndIsLast == \A i \in Instances :
               /\ \A k \in 1..Len(posted[i]) :
                    /\ posted[i][k].kind = "closed" => k = Len(posted[i])
                    /\ posted[i][k].kind \in {"done", "opened"} <=> k = 1
               /\ (inst[i] = "closed") = (\E k \in 1..Len(posted[i]) : posted[i][k].kind = "closed")

\* Under HostEndsExplicitly no instance ends dropped.
NoDroppedEnd == \A i \in Instances : \A k \in 1..Len(posted[i]) : posted[i][k].reason # "dropped"

\* An instance enters for a dial only by the dial's one accepted completion:
\* none for a dial that failed, passed its deadline or was cancelled, and one
\* for a dial that completed.
DialAddsOnce == \A i \in Instances :
                  by[i] # 0 => /\ dial[by[i]] = "done"
                               /\ \A j \in Instances : j # i => by[j] # by[i]

\* An open instance's handle is held: in its handle event, or by the machine.
OpenIsHeld == \A i \in Instances : inst[i] = "open" => held[i] \in {"pending", "claimed"}

\* No instance open at a save is open after the restore.
RestoreLeavesNoneOpen == \A i \in Instances : inst[i] = "open" => born[i] = restores

\* An instance a dial added came in on no listener: a listener is where a host
\* accepts, and the machine reached out for this one.
DialHasNoListener == \A i \in Instances : by[i] # 0 => via[i] = 0

\* No row or refusal of an instance is posted after its closed record: the
\* machine is handed nothing of an instance once it was told it closed.
NoRowAfterClosed == \A i \in Instances : \A k \in 1..Len(posted[i]) :
                      posted[i][k].kind \in Heard =>
                        \A j \in 1..(k - 1) : posted[i][j].kind # "closed"

\* No refusal of an instance says it closes the instance: of a link whose
\* every refusal keeps where its frames start.
NoCloseByRefusal == \A i \in Instances : \A k \in 1..Len(posted[i]) :
                      posted[i][k].kind = "refused" => posted[i][k].reason # "closes"

\* No row or refusal of an instance is posted after a refusal that said it
\* closes the instance: the stream lost where its frames start, and nothing
\* more of it is read.
NothingAfterLost == \A i \in Instances : \A k \in 1..Len(posted[i]) :
                      posted[i][k] = Delivered("lost") =>
                        \A j \in (k + 1)..Len(posted[i]) : posted[i][j].kind \notin Heard

\* What an instance armed leaves it: the driver takes it, or its end returns it.
ArmedLeaves == \A i \in Instances : Armed(i) > 0 ~> Armed(i) = 0

\* A close the machine asked ends the instance.
AskedEnds == \A i \in Instances : asked[i] # "none" ~> inst[i] = "closed"

=============================================================================
