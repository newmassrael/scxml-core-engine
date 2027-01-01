------------------------------ MODULE BlobStore ------------------------------
(***************************************************************************)
(* How a blob is stored whole or not at all, and kept while something      *)
(* holds it (docs/adr/0153, D2 to D5 and D10). An upload writes its bytes  *)
(* under an id of its own that nobody can ask for, a chunk at a time, and  *)
(* one write of the rows makes them a blob and gives its holder a grant. A *)
(* blob is found by what it holds, so an upload of bytes that are kept     *)
(* already is answered with the blob there is, and one that is found       *)
(* damaged is mended by the upload's chunks. A grant names a blob for one  *)
(* holder; a reference on its way from one holder to another is held by    *)
(* what carries it. The blob whose last grant ends is marked, in the write *)
(* that ends it, and a sweep removes its chunks one at a time and then its *)
(* row; an upload of the same bytes meanwhile makes a blob of its own.     *)
(*                                                                         *)
(* The chunks and the rows are two media, as they may be (D2): a chunk     *)
(* written is lost to a stop until its medium has synced it, and a chunk   *)
(* is written without the rows being asked, so an upload whose lease ended *)
(* may still write one that no row names. The medium may change a chunk or *)
(* drop it.                                                                *)
(*                                                                         *)
(* What is promised is six properties. WholeOrAbsent: no reader is given a *)
(* chunk of a blob that was not finished, or told that it has the whole of *)
(* a blob it has a part of. NoDangling: what a grant names, and what a     *)
(* reference on its way names, is a kept blob whose chunks are all there,  *)
(* but for what the medium dropped. CheckedOnly: no chunk the medium       *)
(* changed is handed on. Repaired: no finish answers with a blob that is   *)
(* marked corrupt, which no read gives. Bounded: a stream holds at most    *)
(* one chunk. Collected: an id that nothing needs is in the end removed,   *)
(* its chunks and its row. Each part can be switched off, and TLC must     *)
(* then find a violation.                                                  *)
(*                                                                         *)
(* Taken as given:                                                         *)
(*   A write of the rows is atomic, and durable when it is answered. A     *)
(*   chunk's digest tells a changed chunk, and the digest of the whole     *)
(*   tells an upload whose bytes are not the ones it declared, which       *)
(*   ends as one that is cut.                                              *)
(*                                                                         *)
(* Not modelled: handles and who may ask by one, the bounds of what a      *)
(* holder may hold, the seal, and HTTP. What checks a chunk is one check   *)
(* here: the Merkle root finds a chunk changed together with its digest,   *)
(* and the digest of the whole, after the last chunk, what the last        *)
(* chunk's mark finds where the missing chunk would be.                    *)
(***************************************************************************)
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS
    \* holders, carriers, contents, the chunks of a content, and the ids there are for uploads
    NHolder,
    NCarrier,
    NContent,
    NChunk,
    MaxId,
    \* chunks the medium changes or drops, and stops of the process
    MaxFault,
    MaxStop,
    \* an upload is written under an id nobody can ask for, and not as the blob of its content
    Staged,
    \* a finish never takes back a blob that is being collected
    Generation,
    \* the count of a blob's grants moves in the write that moves a grant
    CountInWrite,
    \* a finish waits until the upload's chunks are durable
    ChunksFirst,
    \* an upload is leased, so one that was cut or stopped ends
    Leased,
    \* a chunk is checked before it is handed on
    CheckedFirst,
    \* the last chunk is marked as the last
    LastMarked,
    \* a finish over a blob marked corrupt gives it the upload's chunks
    Repairs,
    \* what carries a reference holds a grant of its own
    CarrierHolds,
    \* a stream takes its next chunk once it has let go of the one it holds
    OneChunk

Ids == 1..MaxId
Chunks == 1..NChunk
Carriers == 1..NCarrier
\* Who a grant is given to: a holder (a session, a client, an entry of a journal), or a carrier.
Held(h) == <<"holder", h>>
Carried(c) == <<"carrier", c>>

VARIABLES
    \* the rows: what became of each id, the content it is of, and whether it is marked corrupt
    standing,
    content,
    corrupt,
    \* the grants, each who holds it and the id; the count each blob's row holds; and the moves of
    \* it the process still owes, where they are writes of their own
    grants,
    counted,
    owed,
    \* the other medium: each chunk under each id
    medium,
    \* each upload's stream: whether it goes on, the chunks it holds, the chunks it wrote
    upload,
    \* the id each carrier is on its way with, 0 for none
    carries,
    \* the one reader: its state, by whose grant it reads, which id, how far, the chunks it holds
    reader,
    \* the ids a finish made a blob, and whether a finish answered with a blob marked corrupt
    whole,
    spoilt,
    faults,
    stops

rowsVars == <<standing, content, corrupt, grants, counted, owed>>
ghosts == <<whole, spoilt>>
vars == <<rowsVars, medium, upload, carries, reader, ghosts, faults, stops>>

NoUpload == [on |-> FALSE, holds |-> 0, put |-> 0]
NoReader == [is |-> "off", by |-> 0, id |-> 0, at |-> 0, holds |-> <<>>]

Init ==
    /\ standing = [i \in Ids |-> "unused"] /\ content = [i \in Ids |-> 0]
    /\ corrupt = [i \in Ids |-> FALSE]
    /\ grants = {} /\ counted = [i \in Ids |-> 0] /\ owed = [i \in Ids |-> 0]
    /\ medium = [i \in Ids |-> [k \in Chunks |-> "none"]]
    /\ upload = [i \in Ids |-> NoUpload] /\ carries = [c \in Carriers |-> 0]
    /\ reader = NoReader /\ whole = {} /\ spoilt = FALSE /\ faults = 0 /\ stops = 0

-----------------------------------------------------------------------------
Names(all, i) == Cardinality({g \in all : g[2] = i})

\* The write that leaves the grants all, over ids that stand as stand says: the counts move with
\* them, and a blob whose count falls to nothing is marked in the same write. Not CountInWrite:
\* the moves of the counts are owed, each a write of its own after this one.
Grant(all, stand) ==
    /\ grants' = all
    /\ IF CountInWrite
       THEN /\ counted' = [i \in Ids |-> Names(all, i)] /\ UNCHANGED owed
            /\ standing' = [i \in Ids |-> IF stand[i] = "kept" /\ Names(all, i) = 0
                                          THEN "collecting" ELSE stand[i]]
       ELSE /\ owed' = [i \in Ids |-> owed[i] + Names(all, i) - Names(grants, i)]
            /\ standing' = stand /\ UNCHANGED counted

Count(i) ==
    /\ ~CountInWrite /\ owed[i] # 0
    /\ counted' = [counted EXCEPT ![i] = @ + owed[i]] /\ owed' = [owed EXCEPT ![i] = 0]
    /\ standing' = [standing EXCEPT ![i] = IF @ = "kept" /\ counted[i] + owed[i] <= 0
                                           THEN "collecting" ELSE @]
    /\ UNCHANGED <<content, corrupt, grants, medium, upload, carries, reader, ghosts, faults,
                   stops>>

-----------------------------------------------------------------------------
\* An upload begins under the next id. Not Staged: it is the blob of its content from its first
\* byte, and its holder has the grant.
Begin(i, a, h) ==
    /\ standing[i] = "unused" /\ \A j \in Ids : j < i => standing[j] # "unused"
    /\ content' = [content EXCEPT ![i] = a]
    /\ upload' = [upload EXCEPT ![i] = [NoUpload EXCEPT !.on = TRUE]]
    /\ IF Staged
       THEN standing' = [standing EXCEPT ![i] = "staged"] /\ UNCHANGED <<grants, counted, owed>>
       ELSE /\ \A j \in Ids : ~(standing[j] = "kept" /\ content[j] = a)
            /\ Grant(grants \cup {<<Held(h), i>>}, [standing EXCEPT ![i] = "kept"])
    /\ UNCHANGED <<corrupt, medium, carries, reader, ghosts, faults, stops>>

\* The client's next bytes, as many as a chunk, come into the stream.
Take(i) ==
    /\ upload[i].on /\ upload[i].put + upload[i].holds < NChunk
    /\ OneChunk => upload[i].holds = 0
    /\ upload' = [upload EXCEPT ![i].holds = @ + 1]
    /\ UNCHANGED <<rowsVars, medium, carries, reader, ghosts, faults, stops>>

\* A chunk the stream holds is written. The rows are not asked.
Put(i) ==
    /\ upload[i].on /\ upload[i].holds > 0
    /\ medium' = [medium EXCEPT ![i][upload[i].put + 1] = "written"]
    /\ upload' = [upload EXCEPT ![i].holds = @ - 1, ![i].put = @ + 1]
    /\ UNCHANGED <<rowsVars, carries, reader, ghosts, faults, stops>>

Sync(i, k) ==
    /\ medium[i][k] = "written" /\ medium' = [medium EXCEPT ![i][k] = "durable"]
    /\ UNCHANGED <<rowsVars, upload, carries, reader, ghosts, faults, stops>>

\* The connection is cut, the upload is dropped, or its bytes are not the ones it declared.
Cut(i) ==
    /\ upload[i].on /\ upload' = [upload EXCEPT ![i] = NoUpload]
    /\ UNCHANGED <<rowsVars, medium, carries, reader, ghosts, faults, stops>>

Ready(i) ==
    /\ upload[i].on /\ upload[i].put = NChunk
    /\ ChunksFirst => \A k \in Chunks : medium[i][k] # "written"

Alike(i, stand) == {j \in Ids : standing[j] = stand /\ content[j] = content[i]}
Least(ids) == CHOOSE i \in ids : \A j \in ids : i <= j

\* The one write that makes an upload a blob, or answers it with the blob there is, and then the
\* upload's chunks are left to the sweep. Over a blob marked corrupt the two rows exchange their
\* chunks: the blob has the upload's, and the damaged ones are left.
Finish(i, h) ==
    /\ Staged /\ standing[i] = "staged" /\ Ready(i)
    /\ LET kept == Alike(i, "kept")
           back == IF Generation THEN {} ELSE Alike(i, "collecting")
           to == IF kept # {} THEN Least(kept) ELSE IF back # {} THEN Least(back) ELSE i
           mends == Repairs /\ kept # {} /\ corrupt[to]
       IN /\ Grant(grants \cup {<<Held(h), to>>},
                   [j \in Ids |-> IF j = to THEN "kept" ELSE IF j = i THEN "left" ELSE standing[j]])
          /\ IF mends
             THEN /\ medium' = [medium EXCEPT ![to] = medium[i], ![i] = medium[to]]
                  /\ corrupt' = [corrupt EXCEPT ![to] = FALSE]
             ELSE UNCHANGED <<medium, corrupt>>
          /\ whole' = (IF to = i THEN whole \cup {i} ELSE whole)
          /\ spoilt' = (spoilt \/ (kept # {} /\ corrupt[to] /\ ~mends))
    /\ upload' = [upload EXCEPT ![i] = NoUpload]
    /\ UNCHANGED <<content, carries, reader, faults, stops>>

\* Not Staged: a finish is the end of the stream and no more, since what it wrote was the blob.
FinishInPlace(i) ==
    /\ ~Staged /\ Ready(i) /\ whole' = whole \cup {i}
    /\ upload' = [upload EXCEPT ![i] = NoUpload]
    /\ UNCHANGED <<rowsVars, medium, carries, reader, spoilt, faults, stops>>

-----------------------------------------------------------------------------
\* A grant ends where its holder's state no longer reaches the blob, where the run it was given to
\* is never written, and where its holder ends.
End(g) ==
    /\ g \in grants /\ g[1][1] = "holder" /\ Grant(grants \ {g}, standing)
    /\ UNCHANGED <<content, corrupt, medium, upload, carries, reader, ghosts, faults, stops>>

\* A holder sends the reference on, and keeps its own or not. What carries it is given a grant in
\* the write that ends the sender's.
Send(h, i, c, keeps) ==
    /\ <<Held(h), i>> \in grants /\ carries[c] = 0
    /\ carries' = [carries EXCEPT ![c] = i]
    /\ Grant((IF keeps THEN grants ELSE grants \ {<<Held(h), i>>})
                 \cup (IF CarrierHolds THEN {<<Carried(c), i>>} ELSE {}), standing)
    /\ UNCHANGED <<content, corrupt, medium, upload, reader, ghosts, faults, stops>>

\* The receiver takes it in, and is given its own in the write that ends the carrier's.
Receive(c, h) ==
    /\ carries[c] # 0 /\ standing[carries[c]] = "kept"
    /\ carries' = [carries EXCEPT ![c] = 0]
    /\ Grant((grants \ {<<Carried(c), carries[c]>>}) \cup {<<Held(h), carries[c]>>}, standing)
    /\ UNCHANGED <<content, corrupt, medium, upload, reader, ghosts, faults, stops>>

\* What carries it ends, and nobody took it in: it expired, or was cancelled.
Expire(c) ==
    /\ carries[c] # 0 /\ carries' = [carries EXCEPT ![c] = 0]
    /\ Grant(grants \ {<<Carried(c), carries[c]>>}, standing)
    /\ UNCHANGED <<content, corrupt, medium, upload, reader, ghosts, faults, stops>>

-----------------------------------------------------------------------------
\* A read, by the grant of who asks. None begins of a blob marked corrupt.
Open(h, i) ==
    /\ reader.is = "off" /\ <<Held(h), i>> \in grants /\ standing[i] = "kept" /\ ~corrupt[i]
    /\ reader' = [NoReader EXCEPT !.is = "open", !.by = h, !.id = i]
    /\ UNCHANGED <<rowsVars, medium, upload, carries, ghosts, faults, stops>>

Close ==
    /\ reader.is # "off" /\ reader' = NoReader
    /\ UNCHANGED <<rowsVars, medium, upload, carries, ghosts, faults, stops>>

There(i, k) == medium[i][k] \in {"written", "durable", "changed"}

\* The reader takes its next chunk, or it ends: it marks the blob corrupt, or, where no chunk is
\* there and nothing says which one is the last, it says that it gave the whole.
Load ==
    /\ reader.is = "open" /\ reader.at < NChunk /\ <<Held(reader.by), reader.id>> \in grants
    /\ OneChunk => reader.holds = <<>>
    /\ LET i == reader.id
           k == reader.at + 1
       IN IF There(i, k) /\ (CheckedFirst => medium[i][k] # "changed")
          THEN /\ reader' = [reader EXCEPT !.at = k, !.holds = Append(@, medium[i][k])]
               /\ UNCHANGED corrupt
          ELSE IF There(i, k) \/ LastMarked \/ (\E l \in Chunks : l > k /\ There(i, l))
          THEN corrupt' = [corrupt EXCEPT ![i] = TRUE] /\ reader' = NoReader
          ELSE /\ reader.holds = <<>> /\ reader' = [reader EXCEPT !.is = "whole"]
               /\ UNCHANGED corrupt
    /\ UNCHANGED <<standing, content, grants, counted, owed, medium, upload, carries, ghosts,
                   faults, stops>>

\* A chunk goes on to who asked, who is told with the last one that it has the whole.
Hand ==
    /\ reader.is = "open" /\ reader.holds # <<>>
    /\ reader' = [reader EXCEPT
                      !.holds = Tail(@),
                      !.is = IF reader.at = NChunk /\ Len(reader.holds) = 1 THEN "whole" ELSE @]
    /\ UNCHANGED <<rowsVars, medium, upload, carries, ghosts, faults, stops>>

-----------------------------------------------------------------------------
\* An upload's lease ends, though its client may still go on writing.
LeaseEnds(i) ==
    /\ Leased /\ standing[i] = "staged" /\ standing' = [standing EXCEPT ![i] = "left"]
    /\ UNCHANGED <<content, corrupt, grants, counted, owed, medium, upload, carries, reader, ghosts,
                   faults, stops>>

\* A chunk of an id that nothing keeps, whether a row still names it or not.
SweepChunk(i, k) ==
    /\ standing[i] \in {"left", "collecting", "gone"} /\ medium[i][k] # "none"
    /\ medium' = [medium EXCEPT ![i][k] = "none"]
    /\ UNCHANGED <<rowsVars, upload, carries, reader, ghosts, faults, stops>>

SweepRow(i) ==
    /\ standing[i] \in {"left", "collecting"} /\ \A k \in Chunks : medium[i][k] = "none"
    /\ standing' = [standing EXCEPT ![i] = "gone"]
    /\ UNCHANGED <<content, corrupt, grants, counted, owed, medium, upload, carries, reader, ghosts,
                   faults, stops>>

\* What is done in the end: the lease of an upload nobody goes on with ends, and the sweep runs.
Sweep(i) ==
    \/ ~upload[i].on /\ LeaseEnds(i)
    \/ SweepRow(i)
    \/ \E k \in Chunks : SweepChunk(i, k)

-----------------------------------------------------------------------------
\* The medium changes a chunk, or drops it.
Fault(i, k, how) ==
    /\ faults < MaxFault /\ faults' = faults + 1
    /\ standing[i] \in {"staged", "kept"} /\ medium[i][k] = "durable"
    /\ medium' = [medium EXCEPT ![i][k] = how]
    /\ UNCHANGED <<rowsVars, upload, carries, reader, ghosts, stops>>

\* The process stops: its streams end, and the chunks no medium had synced and the moves of the
\* counts it owed are lost.
Stop ==
    /\ stops < MaxStop /\ stops' = stops + 1
    /\ medium' = [i \in Ids |-> [k \in Chunks |-> IF medium[i][k] = "written" THEN "none"
                                                  ELSE medium[i][k]]]
    /\ upload' = [i \in Ids |-> NoUpload] /\ reader' = NoReader /\ owed' = [i \in Ids |-> 0]
    /\ UNCHANGED <<standing, content, corrupt, grants, counted, carries, ghosts, faults>>

Next ==
    \/ \E i \in Ids :
           \/ Take(i) \/ Put(i) \/ Cut(i) \/ FinishInPlace(i) \/ Count(i)
           \/ LeaseEnds(i) \/ SweepRow(i)
           \/ \E h \in 1..NHolder :
                  \/ Finish(i, h) \/ Open(h, i)
                  \/ \E a \in 1..NContent : Begin(i, a, h)
                  \/ \E c \in Carriers, keeps \in BOOLEAN : Send(h, i, c, keeps)
           \/ \E k \in Chunks :
                  \/ Sync(i, k) \/ SweepChunk(i, k)
                  \/ \E how \in {"changed", "dropped"} : Fault(i, k, how)
    \/ \E c \in Carriers :
           \/ Expire(c)
           \/ \E h \in 1..NHolder : Receive(c, h)
    \/ \E g \in grants : End(g)
    \/ Close \/ Load \/ Hand \/ Stop

Spec == Init /\ [][Next]_vars

\* The sweep runs, and time passes for a lease. Nothing says that an upload or a read goes on.
LiveSpec == Spec /\ \A i \in Ids : WF_vars(Sweep(i))

-----------------------------------------------------------------------------
WholeOrAbsent ==
    /\ reader.at > 0 => reader.id \in whole
    /\ reader.is = "whole" => reader.at = NChunk

\* What a grant names, and what a reference on its way does.
Named == {g[2] : g \in grants} \cup ({carries[c] : c \in Carriers} \ {0})

NoDangling == \A i \in Named : standing[i] = "kept" /\ \A k \in Chunks : medium[i][k] # "none"

CheckedOnly == \A n \in 1..Len(reader.holds) : reader.holds[n] # "changed"

Repaired == ~spoilt

Bounded == Len(reader.holds) <= 1 /\ \A i \in Ids : upload[i].holds <= 1

\* An upload that goes on is needed too, until its lease ends.
Needed(i) == i \in Named \/ (standing[i] = "staged" /\ upload[i].on)
Removed(i) == standing[i] = "gone" /\ \A k \in Chunks : medium[i][k] = "none"

Collected == \A i \in Ids : (standing[i] # "unused" /\ ~Needed(i)) ~> (Removed(i) \/ Needed(i))

=============================================================================
