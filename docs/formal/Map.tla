-------------------------------- MODULE Map --------------------------------
(***************************************************************************)
(* A map and a set as every lane holds them (docs/adr/0156, D17; ADR 0108 *)
(* D1 and D2): a map is the sequence of its entries <<k, v>> in the order  *)
(* their keys were first put, and a set the sequence of its keys in that   *)
(* order. A walk, the saved form and the snapshot read that order on every *)
(* lane, so a model that forgot it would accept a run walked in another.   *)
(* Two maps are never compared (ADR 0108 D2): what reads a map by its      *)
(* contents reads it as a set (AsSet), or through Compare.tla.             *)
(*                                                                         *)
(* A put inserts its key last or replaces its value where it stands, and   *)
(* answers "inserted", "replaced" or "full", the variants of               *)
(* sce:std/collection/put_outcome.scxml; a remove answers "removed" or     *)
(* "absent", those of remove_outcome.scxml.                                *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in what this module formalises, *)
(* and each taken out by a run of MapLaws:                                 *)
(*   PutInPlace      a put of a present key replaces its value where it    *)
(*                   stands, else it appends the key again                 *)
(*   WalkInPutOrder  a walk reads the entries in the order their keys      *)
(*                   were first put, else in the order of the keys         *)
(***************************************************************************)
EXTENDS Checked

CONSTANTS
    \* @type: Bool;
    PutInPlace,
    \* @type: Bool;
    WalkInPutOrder

\* Whether the map m holds the key k.
\* @type: (Seq(<<k, v>>), k) => Bool;
MapHas(m, k) == \E i \in DOMAIN m : m[i][1] = k

\* The value of k in m, or out-of-range where m holds no k (a read of an
\* absent key, and a nested target whose outer key is absent).
\* @type: (Seq(<<k, v>>), k) => Ok(v) | Fail(Str) | Beyond(UNIT);
MapGet(m, k) ==
    LET \* @type: (Ok(v) | Fail(Str) | Beyond(UNIT), <<k, v>>) => Ok(v) | Fail(Str) | Beyond(UNIT);
        ValueAtKey(found, entry) == IF entry[1] = k THEN Ok(entry[2]) ELSE found
    IN FoldSeqLeftStrict(ValueAtKey, Fail(OutOfRange), m)

\* The number of entries, len(m).
\* @type: Seq(<<k, v>>) => Int;
MapLen(m) == Len(m)

\* The keys of m in the order they were first put.
\* @type: Seq(<<k, v>>) => Seq(k);
MapKeys(m) ==
    LET \* @type: (Seq(k), <<k, v>>) => Seq(k);
        Key(ks, entry) == Append(ks, entry[1])
    IN FoldSeqLeftStrict(Key, <<>>, m)

\* m[k] = v in a map of at most capacity entries: the map after it and the
\* outcome. A present key's value is replaced where it stands; an absent key
\* is inserted last, or not at all where the map is full.
\* @type: (Seq(<<k, v>>), k, v, Int) => {map: Seq(<<k, v>>), outcome: Str};
MapPut(m, k, v, capacity) ==
    LET \* @type: (Seq(<<k, v>>), <<k, v>>) => Seq(<<k, v>>);
        Replace(acc, entry) == Append(acc, IF entry[1] = k THEN <<k, v>> ELSE entry)
    IN IF MapHas(m, k)
       THEN [map |-> IF PutInPlace THEN FoldSeqLeftStrict(Replace, <<>>, m) ELSE Append(m, <<k, v>>),
             outcome |-> "replaced"]
       ELSE IF Len(m) >= capacity THEN [map |-> m, outcome |-> "full"]
       ELSE [map |-> Append(m, <<k, v>>), outcome |-> "inserted"]

\* The key k taken out of m: the map after it and the outcome.
\* @type: (Seq(<<k, v>>), k) => {map: Seq(<<k, v>>), outcome: Str};
MapRemove(m, k) ==
    LET \* @type: <<k, v>> => Bool;
        OtherKey(entry) == entry[1] # k
    IN [map |-> SelectSeq(m, OtherKey), outcome |-> IF MapHas(m, k) THEN "removed" ELSE "absent"]

\* The map with no entry.
\* @type: Seq(<<k, v>>) => Seq(<<k, v>>);
MapClear(m) == SubSeq(m, 1, 0)

\* The entries of m in the order a walk reads them: the order their keys were
\* first put. KeyBefore is a strict total order of the keys, which only the
\* walk WalkInPutOrder taken out reads, by an insertion sort.
\* @type: (Seq(<<k, v>>), (k, k) => Bool) => Seq(<<k, v>>);
MapWalk(m, KeyBefore(_, _)) ==
    LET \* @type: (Seq(<<k, v>>), <<k, v>>) => Seq(<<k, v>>);
        Insert(sorted, entry) ==
            LET \* @type: <<k, v>> => Bool;
                Before(e) == KeyBefore(e[1], entry[1])
                \* @type: <<k, v>> => Bool;
                After(e) == ~KeyBefore(e[1], entry[1])
            IN SelectSeq(sorted, Before) \o <<entry>> \o SelectSeq(sorted, After)
    IN IF WalkInPutOrder THEN m ELSE FoldSeqLeftStrict(Insert, <<>>, m)

\* A map or a set read by its contents: its entries, or its keys, as a set.
\* @type: Seq(a) => Set(a);
AsSet(m) == Range(m)

\* Whether the set s holds the key k.
\* @type: (Seq(k), k) => Bool;
SetHas(s, k) == \E i \in DOMAIN s : s[i] = k

\* k put into a set of at most capacity keys: a present key stays where it
\* stands, and answers "replaced", as a map's put of it does.
\* @type: (Seq(k), k, Int) => {set: Seq(k), outcome: Str};
SetPut(s, k, capacity) ==
    IF SetHas(s, k) THEN [set |-> IF PutInPlace THEN s ELSE Append(s, k), outcome |-> "replaced"]
    ELSE IF Len(s) >= capacity THEN [set |-> s, outcome |-> "full"]
    ELSE [set |-> Append(s, k), outcome |-> "inserted"]

\* @type: (Seq(k), k) => {set: Seq(k), outcome: Str};
SetRemove(s, k) ==
    LET \* @type: k => Bool;
        OtherElement(x) == x # k
    IN [set |-> SelectSeq(s, OtherElement), outcome |-> IF SetHas(s, k) THEN "removed" ELSE "absent"]

\* The predicate of a map<K, V>[n], with P and Q the predicates of K and V:
\* no two keys equal, at most n entries.
\* @type: (Seq(<<k, v>>), Int, k => Bool, v => Bool) => Bool;
IsMap(m, n, P(_), Q(_)) ==
    /\ Len(m) <= n
    /\ \A i, j \in DOMAIN m : i # j => m[i][1] # m[j][1]
    /\ \A i \in DOMAIN m : P(m[i][1]) /\ Q(m[i][2])

\* The predicate of a set<K>[n].
\* @type: (Seq(k), Int, k => Bool) => Bool;
IsSet(s, n, P(_)) ==
    /\ Len(s) <= n
    /\ \A i, j \in DOMAIN s : i # j => s[i] # s[j]
    /\ \A i \in DOMAIN s : P(s[i])

=============================================================================
