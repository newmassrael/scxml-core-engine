------------------------------ MODULE MapLaws ------------------------------
(***************************************************************************)
(* The laws of Map.tla over a small domain (docs/adr/0156, D17): every map *)
(* of at most two entries over three keys and two values, with a capacity *)
(* of two, and each put, remove and read of a key and a value of them.    *)
(***************************************************************************)
EXTENDS Map

VARIABLES m,   \* a map
          k,   \* a key
          v    \* a value

vars == <<m, k, v>>

Keys == {1, 2, 3}
Vals == {0, 1}
Capacity == 2

Maps ==
    {<<>>}
    \cup {<<<<x, y>>>> : x \in Keys, y \in Vals}
    \cup {pair \in {<<<<x1, y1>>, <<x2, y2>>>> : x1 \in Keys, y1 \in Vals, x2 \in Keys, y2 \in Vals} :
              pair[1][1] # pair[2][1]}

Init == m \in Maps /\ k \in Keys /\ v \in Vals

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

KeyLess(x, y) == x < y

\* A put replaces a present key's value where it stands, inserts an absent
\* one last, and refuses one past the capacity; a remove takes the key out
\* and keeps the order of the rest; a read finds what was put.
MapContract ==
    LET put == MapPut(m, k, v, Capacity)
        removed == MapRemove(m, k)
    IN /\ IsMap(put.map, Capacity, LAMBDA x : x \in Keys, LAMBDA y : y \in Vals)
       /\ IF MapHas(m, k)
          THEN /\ put.outcome = "replaced"
               /\ MapKeys(put.map) = MapKeys(m)
               /\ MapGet(put.map, k) = Ok(v)
          ELSE IF MapLen(m) >= Capacity
          THEN put.outcome = "full" /\ put.map = m
          ELSE put.outcome = "inserted" /\ put.map = Append(m, <<k, v>>)
       /\ removed.outcome = IF MapHas(m, k) THEN "removed" ELSE "absent"
       /\ ~MapHas(removed.map, k)
       /\ MapKeys(removed.map) = SelectSeq(MapKeys(m), LAMBDA x : x # k)
       /\ MapHas(m, k) <=> IsOk(MapGet(m, k))
       /\ ~MapHas(m, k) => MapGet(m, k) = Fail(OutOfRange)
       /\ MapClear(m) = <<>>
       /\ AsSet(put.map) = (AsSet(m) \ {<<k, y>> : y \in Vals}) \cup {<<k, v>>}
              \/ put.outcome = "full"
       /\ SetPut(MapKeys(m), k, Capacity).set = MapKeys(put.map)
       /\ SetRemove(MapKeys(m), k).set = MapKeys(removed.map)

\* A walk reads the entries in the order their keys were first put.
WalkReadsPutOrder == MapWalk(m, KeyLess) = m

=============================================================================
