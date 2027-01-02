-------------------------------- MODULE View --------------------------------
(***************************************************************************)
(* The meaning of a view's plan (docs/adr/0151, D7 and step 4 of its order *)
(* of work): the operators of the reference evaluator, sce-view-reference, *)
(* over one domain of values. A machine's model that holds a view with a   *)
(* viewer extends this module, and writes the plan of each view it holds   *)
(* as operators of its own over these, one viewer's rows at a time.        *)
(*                                                                         *)
(* A value is <<kind, payload>>, the kinds numbered as value.rs numbers    *)
(* them: absent 0 (payload 0), a truth 1, an integer 2, a decimal 5        *)
(* (<<its scale, its coefficient>>, docs/adr/0162), a text 6 (its code     *)
(* points), bytes 7, a list 8 (its values), a record 9 (its fields, each   *)
(* <<name, value>>, in the order its schema declares them), and a JSON     *)
(* object 10, which the evaluator holds as its text. A floating            *)
(* value has no kind here: a model refuses one where it is declared. Two   *)
(* values of one type are one value when TLA+ says they are equal, which   *)
(* is D2's equality over these kinds, and VwCmp is D2's comparison, which  *)
(* tells two decimals of two scales apart by their numbers.                *)
(*                                                                         *)
(* The arithmetic of decimals is Decimal.tla's. The build proves that each *)
(* operation of a plan has a result of its type, so one that answers Fail  *)
(* or Beyond here has no value: TLC ends with an error there, as it does   *)
(* where an integer of a plan leaves its range, and never with a verdict.  *)
(*                                                                         *)
(* A row is a function from the names in scope (the aliases of a scan and  *)
(* a join, the columns of a select or a group, and "_viewer") to values.   *)
(*                                                                         *)
(* The parts, each a constant that is TRUE in the rule a plan is held to   *)
(* (backends/rust/view-reference/src/lifted.rs), and each taken out by a   *)
(* run of a model of docs/formal/documents/view_desk.scxml:                *)
(*   FilterFirst    a table is read through its filter before a join      *)
(*                  meets its rows, else the filter of the first join's   *)
(*                  right side keeps the joined rows after the join        *)
(*   JoinOnViewers  a join meets one viewer's rows with that viewer's,     *)
(*                  else with the rows of every viewer kept                *)
(* Viewers is the set of the viewers kept, each an integer: the identity   *)
(* itself, or the number of a kind and an identity, which the operator     *)
(* View_<id>_Who a model writes beside a view's plan gives the principal   *)
(* of (docs/adr/0194, the amendment of 2026-12-27, A2).                    *)
(***************************************************************************)
EXTENDS Integers, Sequences, FiniteSets, Decimal

CONSTANTS
    FilterFirst,
    JoinOnViewers,
    Viewers

VwAbsent == <<0, 0>>
VwBool(b) == <<1, b>>
VwInt(n) == <<2, n>>
VwDecimal(scale, coefficient) == <<5, <<scale, coefficient>> >>
VwText(points) == <<6, points>>
VwBytes(bytes) == <<7, bytes>>
VwList(values) == <<8, values>>
VwRecord(fields) == <<9, fields>>
\* A JSON object of no schema (docs/adr/0163, "Amendment (2026-12-27)", V5),
\* the function Values.tla holds one as. A view carries one whole and is told
\* whether two are one, and a plan that would order rows by one is refused, so
\* VwCmp has no case of it.
VwObject(v) == <<10, v>>

\* Whether the value is there.
VwPresent(x) == x[1] # 0

\* Whether the value is the truth TRUE.
VwHolds(x) == x = VwBool(TRUE)

VwSign(a, b) == IF a < b THEN -1 ELSE IF a > b THEN 1 ELSE 0

\* How many digits more than from the scale to has, where it has more: the power
\* of ten a coefficient at from is raised by to be at to.
VwRaise(from, to) == IF to > from THEN to - from ELSE 0

\* The order of two decimals, <<scale, coefficient>> each: that of their numbers.
VwDecimalCmp(s, t) == DecimalOrder(VwRaise(s[1], t[1]), VwRaise(t[1], s[1]), s[2], t[2])

RECURSIVE VwCmp(_, _), VwValuesCmp(_, _), VwFieldsCmp(_, _), VwNumbersCmp(_, _)

\* Two sequences of numbers, a prefix first.
VwNumbersCmp(s, t) ==
    IF s = <<>> THEN (IF t = <<>> THEN 0 ELSE -1)
    ELSE IF t = <<>> THEN 1
    ELSE IF Head(s) # Head(t) THEN VwSign(Head(s), Head(t))
    ELSE VwNumbersCmp(Tail(s), Tail(t))

\* Two sequences of values, a prefix first.
VwValuesCmp(s, t) ==
    IF s = <<>> THEN (IF t = <<>> THEN 0 ELSE -1)
    ELSE IF t = <<>> THEN 1
    ELSE LET c == VwCmp(Head(s), Head(t))
         IN IF c # 0 THEN c ELSE VwValuesCmp(Tail(s), Tail(t))

\* Two records' fields, by their values in the order they are declared.
VwFieldsCmp(s, t) ==
    IF s = <<>> THEN (IF t = <<>> THEN 0 ELSE -1)
    ELSE IF t = <<>> THEN 1
    ELSE LET c == VwCmp(Head(s)[2], Head(t)[2])
         IN IF c # 0 THEN c ELSE VwFieldsCmp(Tail(s), Tail(t))

\* D2's comparison, -1, 0 or 1: the kinds first (an absent value before every
\* value there), then false before true, an integer and a decimal by its number,
\* a text by its code points and bytes as unsigned bytes, a list by its values
\* and a record by its fields' values.
VwCmp(a, b) ==
    IF a[1] # b[1] THEN VwSign(a[1], b[1])
    ELSE CASE a[1] = 0 -> 0
           [] a[1] = 1 -> (IF a[2] = b[2] THEN 0 ELSE IF a[2] THEN 1 ELSE -1)
           [] a[1] = 2 -> VwSign(a[2], b[2])
           [] a[1] = 5 -> VwDecimalCmp(a[2], b[2])
           [] a[1] \in {6, 7} -> VwNumbersCmp(a[2], b[2])
           [] a[1] = 8 -> VwValuesCmp(a[2], b[2])
           [] a[1] = 9 -> VwFieldsCmp(a[2], b[2])

\* The field name of a record, absent where it holds none or the value is no
\* record.
VwField(x, name) ==
    IF x[1] = 9 /\ \E i \in DOMAIN x[2] : x[2][i][1] = name
    THEN x[2][CHOOSE i \in DOMAIN x[2] : x[2][i][1] = name][2]
    ELSE VwAbsent

RECURSIVE VwFields(_, _)
VwFields(x, names) ==
    IF names = <<>> THEN x ELSE VwFields(VwField(x, Head(names)), Tail(names))

\* The value the dotted name path reads of the row env: the name first, then
\* each field.
VwName(env, path) ==
    VwFields(IF Head(path) \in DOMAIN env THEN env[Head(path)] ELSE VwAbsent, Tail(path))

\* The column name of the row env, absent where it holds none.
VwAt(env, name) == IF name \in DOMAIN env THEN env[name] ELSE VwAbsent

\* The decimal of the scale scale an operation of Decimal.tla found.
VwFound(scale, found) == CASE IsOk(found) -> VwDecimal(scale, ValueOf(found))

\* The sum, the difference and the product of two decimals s and t, <<scale,
\* coefficient>> each: exact, a sum at the greater scale of the two and a product
\* at the two added, of at most the 38 digits a decimal has (docs/adr/0162, D3).
VwDecimalAdd(s, t) ==
    VwFound(s[1] + VwRaise(s[1], t[1]),
            DecimalSum(38, VwRaise(s[1], t[1]), VwRaise(t[1], s[1]), s[2], t[2]))
VwDecimalSub(s, t) ==
    VwFound(s[1] + VwRaise(s[1], t[1]),
            DecimalDifference(38, VwRaise(s[1], t[1]), VwRaise(t[1], s[1]), s[2], t[2]))
VwDecimalMul(s, t) == VwFound(s[1] + t[1], DecimalProduct(38, s[2], t[2]))

\* The number x, an integer or a decimal of no more fraction digits, as a decimal
\* of p digits at the scale scale (docs/adr/0162, D5); an absent value stays so.
VwToDecimal(p, scale, x) ==
    CASE x[1] = 0 -> x
      [] x[1] = 2 -> VwFound(scale, DecimalStore(p, scale, x[2]))
      [] x[1] = 5 /\ x[2][1] <= scale ->
           VwFound(scale, DecimalStore(p, scale - x[2][1], x[2][2]))

\* The integer the decimal x, of no fraction digits, is; an absent value stays so.
VwToInteger(x) ==
    CASE x[1] = 0 -> x
      [] x[1] = 5 /\ x[2][1] = 0 -> VwInt(x[2][2])

\* The mode whose number in sce:std/decimal/rounding.scxml is the integer x.
VwMode(x) ==
    CASE x = VwInt(0) -> "ties_to_even"
      [] x = VwInt(1) -> "ties_to_away"
      [] x = VwInt(2) -> "toward_positive"
      [] x = VwInt(3) -> "toward_negative"
      [] x = VwInt(4) -> "toward_zero"

\* A decimal, the product of two and the quotient of two, each rounded once by
\* the mode to p digits at the scale scale (docs/adr/0162, D4).
VwQuantize(p, scale, mode, x) ==
    VwFound(scale, DecimalQuantize(p, VwRaise(x[2][1], scale), VwRaise(scale, x[2][1]),
                                   x[2][2], VwMode(mode)))
VwRoundingMul(p, scale, mode, a, b) ==
    VwFound(scale, DecimalRoundingProduct(p, VwRaise(a[2][1] + b[2][1], scale),
                                          VwRaise(scale, a[2][1] + b[2][1]),
                                          a[2][2], b[2][2], VwMode(mode)))
VwRoundingDiv(p, scale, mode, a, b) ==
    VwFound(scale, DecimalRoundingQuotient(p, VwRaise(a[2][1], scale + b[2][1]),
                                           VwRaise(scale + b[2][1], a[2][1]),
                                           a[2][2], b[2][2], VwMode(mode)))

\* The operations of an expression (sce-view-reference's expr.rs): a sum of
\* two texts is the two joined, and a quotient is truncated toward zero.
VwNeg(x) == IF x[1] = 5 THEN VwFound(x[2][1], DecimalNegate(x[2][2])) ELSE VwInt(-x[2])
VwNot(x) == VwBool(~VwHolds(x))
VwAdd(a, b) ==
    IF a[1] = 5 THEN VwDecimalAdd(a[2], b[2])
    ELSE IF a[1] = 6 THEN VwText(a[2] \o b[2])
    ELSE VwInt(a[2] + b[2])
VwSub(a, b) == IF a[1] = 5 THEN VwDecimalSub(a[2], b[2]) ELSE VwInt(a[2] - b[2])
VwMul(a, b) == IF a[1] = 5 THEN VwDecimalMul(a[2], b[2]) ELSE VwInt(a[2] * b[2])
VwMagnitude(n) == IF n >= 0 THEN n ELSE -n
VwQuotient(n, m) ==
    LET q == VwMagnitude(n) \div VwMagnitude(m)
    IN IF (n >= 0) = (m >= 0) THEN q ELSE -q
VwDiv(a, b) == VwInt(VwQuotient(a[2], b[2]))
VwRem(a, b) == VwInt(a[2] - b[2] * VwQuotient(a[2], b[2]))
VwEq(a, b) == VwBool(VwCmp(a, b) = 0)
VwNe(a, b) == VwBool(VwCmp(a, b) # 0)
VwLt(a, b) == VwBool(VwCmp(a, b) = -1)
VwGt(a, b) == VwBool(VwCmp(a, b) = 1)
VwLe(a, b) == VwBool(VwCmp(a, b) # 1)
VwGe(a, b) == VwBool(VwCmp(a, b) # -1)
VwAnd(a, b) == VwBool(VwHolds(a) /\ VwHolds(b))
VwOr(a, b) == VwBool(VwHolds(a) \/ VwHolds(b))
VwCoalesce(a, b) == IF VwPresent(a) THEN a ELSE b
VwIf(c, a, b) == IF VwHolds(c) THEN a ELSE b
VwMax(a, b) == IF a[2] >= b[2] THEN a ELSE b
VwMin(a, b) == IF a[2] <= b[2] THEN a ELSE b

RECURSIVE VwFlat(_)
\* The sequences of a sequence, one after another.
VwFlat(ss) == IF ss = <<>> THEN <<>> ELSE Head(ss) \o VwFlat(Tail(ss))

\* The elements of a set of integers in ascending order.
VwAscending(set) ==
    [k \in 1..Cardinality(set) |-> CHOOSE i \in set : Cardinality({j \in set : j < i}) = k - 1]

\* The viewers kept, in the order of their identities: the order a join
\* across viewers meets their rows in.
VwViewerOrder == VwAscending(Viewers)

\* s without its element at i, the others in their order.
VwRemoveAt(s, i) == [j \in 1..(Len(s) - 1) |-> IF j < i THEN s[j] ELSE s[j + 1]]

\* The elements of s.
VwRange(s) == {s[i] : i \in DOMAIN s}

\* A row of a join: the left row's names, and the right row's beside them.
VwMerged(l, r) == [n \in DOMAIN l \cup DOMAIN r |-> IF n \in DOMAIN l THEN l[n] ELSE r[n]]

\* row with the column name holding value.
VwPut(row, name, value) == [n \in DOMAIN row \cup {name} |-> IF n = name THEN value ELSE row[n]]

\* A row a filter keeps for the viewer v: it carries its viewer.
VwWithViewer(row, v) == VwPut(row, "_viewer", VwInt(v))

\* What a projection of row carries over: its viewer.
VwCarried(row) ==
    IF "_viewer" \in DOMAIN row
    THEN [n \in {"_viewer"} |-> row["_viewer"]]
    ELSE [n \in {} |-> VwAbsent]

\* row with each alias of aliases absent: a left row no right row met.
VwAbsentAliases(row, aliases) ==
    [n \in DOMAIN row \cup aliases |-> IF n \in aliases THEN VwAbsent ELSE row[n]]

\* The rows of rows Cond holds of, in their order.
VwWhere(rows, Cond(_)) == VwFlat([i \in DOMAIN rows |-> IF Cond(rows[i]) THEN <<rows[i]>> ELSE <<>>])

\* Each left row met with each right row On holds of, in the order of the
\* left rows and then the right ones; on a left join (outer), a left row
\* none meets with the aliases of the right side absent.
VwJoin(lefts, rights, outer, absent, On(_)) ==
    VwFlat([i \in DOMAIN lefts |->
        LET met == VwFlat([j \in DOMAIN rights |->
                       LET row == VwMerged(lefts[i], rights[j])
                       IN IF On(row) THEN <<row>> ELSE <<>>])
        IN IF met = <<>> /\ outer THEN <<VwAbsentAliases(lefts[i], absent)>> ELSE met])

\* One row per row, the columns Fields gives.
VwSelect(rows, Fields(_)) == [i \in DOMAIN rows |-> Fields(rows[i])]

\* Two values of one key of an order, each of whose flags is <<descending,
\* absent first>>: an absent value where the key puts it, two present ones
\* by D2's comparison, reversed where descending.
VwKeyCmp(a, b, flags) ==
    IF ~VwPresent(a) /\ ~VwPresent(b) THEN 0
    ELSE IF ~VwPresent(a) THEN (IF flags[2] THEN -1 ELSE 1)
    ELSE IF ~VwPresent(b) THEN (IF flags[2] THEN 1 ELSE -1)
    ELSE IF flags[1] THEN -VwCmp(a, b) ELSE VwCmp(a, b)

RECURSIVE VwKeysCmp(_, _, _)
VwKeysCmp(ks, ls, flags) ==
    IF ks = <<>> THEN 0
    ELSE LET c == VwKeyCmp(Head(ks), Head(ls), Head(flags))
         IN IF c # 0 THEN c ELSE VwKeysCmp(Tail(ks), Tail(ls), Tail(flags))

\* rows in the order of the keys Keys gives each, the flags of each key in
\* flags; rows of equal keys in the order they came in (a stable sort).
VwOrdered(rows, Keys(_), flags) ==
    LET keys == [i \in DOMAIN rows |-> Keys(rows[i])]
        Before(i, j) ==
            LET c == VwKeysCmp(keys[i], keys[j], flags)
            IN c < 0 \/ (c = 0 /\ i < j)
        place == [i \in DOMAIN rows |-> Cardinality({j \in DOMAIN rows : Before(j, i)}) + 1]
    IN [p \in DOMAIN rows |-> rows[CHOOSE i \in DOMAIN rows : place[i] = p]]

\* The first n rows of rows.
VwFirst(rows, n) == IF Len(rows) <= n THEN rows ELSE SubSeq(rows, 1, n)

\* The value of a view or of a nest: the first bound rows of rows, each the
\* record Result makes of it, and the count of them all.
VwCut(rows, bound, Result(_)) ==
    LET kept == VwFirst(rows, bound)
    IN VwRecord(<< <<"rows", VwList([i \in DOMAIN kept |-> Result(kept[i])])>>,
                   <<"total", VwInt(Len(rows))>> >>)

\* One row per value of the keys By gives, in D2's order of the keys, each
\* the row Out makes of the group's rows, in the order they came in.
VwGrouped(rows, By(_), Out(_)) ==
    LET keys == [i \in DOMAIN rows |-> By(rows[i])]
        distinct == {keys[i] : i \in DOMAIN rows}
        order == [k \in 1..Cardinality(distinct) |->
                     CHOOSE key \in distinct :
                         Cardinality({other \in distinct : VwValuesCmp(other, key) < 0}) = k - 1]
        group(key) == VwFlat([i \in DOMAIN rows |-> IF keys[i] = key THEN <<rows[i]>> ELSE <<>>])
    IN [g \in DOMAIN order |-> Out(group(order[g]))]

\* The values Of gives of rows that are there, in the order of the rows.
VwPresentOf(rows, Of(_)) ==
    VwFlat([i \in DOMAIN rows |-> IF VwPresent(Of(rows[i])) THEN <<Of(rows[i])>> ELSE <<>>])

RECURSIVE VwIntegerSum(_)
VwIntegerSum(values) == IF values = <<>> THEN 0 ELSE Head(values)[2] + VwIntegerSum(Tail(values))

RECURSIVE VwDecimalsSum(_, _)
\* The sum of values, decimals of the scale scale each.
VwDecimalsSum(scale, values) ==
    IF values = <<>> THEN VwDecimal(scale, 0)
    ELSE VwAdd(Head(values), VwDecimalsSum(scale, Tail(values)))

\* The aggregates of a group's rows.
VwCount(rows) == VwInt(Len(rows))
VwSum(rows, Of(_)) == VwInt(VwIntegerSum(VwPresentOf(rows, Of)))
VwDecimalSum(scale, rows, Of(_)) == VwDecimalsSum(scale, VwPresentOf(rows, Of))
VwLeast(rows, Of(_)) ==
    LET values == VwRange(VwPresentOf(rows, Of))
    IN IF values = {} THEN VwAbsent ELSE CHOOSE x \in values : \A y \in values : VwCmp(x, y) # 1
VwGreatest(rows, Of(_)) ==
    LET values == VwRange(VwPresentOf(rows, Of))
    IN IF values = {} THEN VwAbsent ELSE CHOOSE x \in values : \A y \in values : VwCmp(x, y) # -1
VwNest(rows, Keys(_), flags, bound, Record(_)) == VwCut(VwOrdered(rows, Keys, flags), bound, Record)

(***************************************************************************)
(* A view read by pages, with the values of its parameters (docs/adr/0194, *)
(* D9). The arguments of a read are drawn from the rows there are, and     *)
(* none is lost by it: a parameter stands once, against one column, so a   *)
(* value no row holds in it selects what every other such value does, and  *)
(* a key read after stands between two rows, or at one.                    *)
(***************************************************************************)

\* A value after x of its kind, and one before it. An integer, a decimal of one
\* scale, a text and a byte string have no value between x and the one after it.
\* A truth has the two values, and x stands for the value there is none of.
RECURSIVE VwPast(_)
VwPast(x) ==
    CASE x[1] = 0 -> x
      [] x[1] = 1 -> VwBool(TRUE)
      [] x[1] = 2 -> (IF x[2] < 2147483647 THEN VwInt(x[2] + 1) ELSE x)
      [] x[1] = 5 -> (IF x[2][2] < 2147483647 THEN VwDecimal(x[2][1], x[2][2] + 1) ELSE x)
      [] x[1] \in {6, 7} -> <<x[1], Append(x[2], 0)>>
      [] x[1] = 8 -> VwList(Append(x[2], VwAbsent))
      [] x[1] = 9 ->
           (IF x[2] = <<>> THEN x
            ELSE VwRecord([i \in DOMAIN x[2] |->
                     IF i = Len(x[2]) THEN <<x[2][i][1], VwPast(x[2][i][2])>> ELSE x[2][i]]))

VwBefore(x) ==
    CASE x[1] = 1 -> VwBool(FALSE)
      [] x[1] = 2 -> (IF x[2] > -2147483647 THEN VwInt(x[2] - 1) ELSE x)
      [] x[1] = 5 -> (IF x[2][2] > -2147483647 THEN VwDecimal(x[2][1], x[2][2] - 1) ELSE x)
      [] x[1] \in {6, 7} ->
           (IF x[2] # <<>> /\ x[2][Len(x[2])] = 0
            THEN <<x[1], SubSeq(x[2], 1, Len(x[2]) - 1)>> ELSE x)
      [] OTHER -> x

\* The values a lookup of a column that holds values is read with: each of
\* them, and one that is none of them, one past the greatest. least is a value
\* of the column's type.
VwAsked(values, least) ==
    LET all == values \cup {least}
        greatest == CHOOSE x \in all : \A y \in all : VwCmp(x, y) # -1
    IN all \cup {VwPast(greatest)}

\* The values a bound of a column that holds values is read with: each of them,
\* one before it and one after it, so a strict bound and one that is not are
\* told apart at each.
VwBounds(values, least) ==
    UNION {{VwBefore(x), x, VwPast(x)} : x \in values \cup {least}}

\* How many of rows, in their order, stand at or before the key after, which is
\* <<>> where a read names none.
VwPassed(rows, Keys(_), flags, after) ==
    IF after = <<>> THEN 0
    ELSE Cardinality({i \in DOMAIN rows : VwKeysCmp(Keys(rows[i]), after, flags) < 1})

\* The page (D4) of rows, a binding's rows in their order: of those whose seek
\* key Keys gives is after the key after, the first of at most limit and bound,
\* each the record Result makes of it; the count of rows; and, where a row
\* follows the last one shown, what After makes of that one. after is <<>>
\* where the read names no key.
VwPage(rows, Keys(_), flags, after, limit, bound, Result(_), After(_)) ==
    LET passed == VwPassed(rows, Keys, flags, after)
        asked == IF limit < bound THEN limit ELSE bound
        last == IF passed + asked < Len(rows) THEN passed + asked ELSE Len(rows)
        shown == SubSeq(rows, passed + 1, last)
    IN [rows |-> VwList([i \in DOMAIN shown |-> Result(shown[i])]),
        total |-> VwInt(Len(rows)),
        next |-> IF shown # <<>> /\ last < Len(rows) THEN After(shown[Len(shown)]) ELSE VwAbsent]

(***************************************************************************)
(* A view searched by the members of a JSON object, contains(col, $p)      *)
(* (docs/adr/0194, the amendment of 2026-12-31, B2). The rows of a binding *)
(* are those of its other parameters, and the object asked for says which  *)
(* of their lists a read looks at and which of the rows it shows.          *)
(***************************************************************************)

\* The objects a column that holds the objects values is searched by: each of at
\* most members members the values have, and one of a member no value has, whose
\* text is empty and so is no JSON text. None is lost: a row has every member
\* asked for only where each is one the values have, and of a member no row has
\* the list is empty, and the shortest.
VwSearched(values, members) ==
    LET pairs == UNION {{<<name, x[2][name]>> : name \in DOMAIN x[2]} : x \in values}
        names == {pair[1] : pair \in pairs}
        texts == {pair[2] : pair \in pairs}
        parts == UNION {{part \in [some -> texts] : \A name \in some : <<name, part[name]>> \in pairs}
                        : some \in {some \in SUBSET names : Cardinality(some) <= members}}
    IN {VwObject(part) : part \in parts \cup {[name \in {<<>>} |-> <<>>]}}

\* The page (B2) of rows, a binding's rows in their order, that a read of the
\* object asked gives, Object giving the object of a row. For each member asked
\* for there is the list of the rows after the key after that have it, and for
\* none the list of all of them; the read looks at the rows of the shortest, of
\* two as short the one whose member's name is first, until it has shown as many
\* as limit and bound let it, has looked at examines of them, or the list ends. It
\* shows those that have every member, and next is what After makes of the last
\* one it looked at, where the list has a row after it.
VwSearchPage(rows, Keys(_), flags, Object(_), asked, after, limit, bound, examines, Result(_), After(_)) ==
    LET part == asked[2]
        rest == SubSeq(rows, VwPassed(rows, Keys, flags, after) + 1, Len(rows))
        list == [name \in DOMAIN part |->
                    VwWhere(rest, LAMBDA row : JsonContains(Object(row)[2], [n \in {name} |-> part[n]]))]
        First(name, other) ==
            \/ Len(list[name]) < Len(list[other])
            \/ Len(list[name]) = Len(list[other]) /\ VwNumbersCmp(name, other) < 1
        read == IF DOMAIN part = {} THEN rest
                ELSE list[CHOOSE name \in DOMAIN part : \A other \in DOMAIN part : First(name, other)]
        Shows(row) == JsonContains(Object(row)[2], part)
        most == IF limit < bound THEN limit ELSE bound
        shown == [k \in 0..Len(read) |-> Cardinality({i \in 1..k : Shows(read[i])})]
        looked == CHOOSE k \in 0..Len(read) :
                      /\ k = Len(read) \/ k = examines \/ shown[k] = most
                      /\ \A j \in 0..(k - 1) : j # examines /\ shown[j] # most
        page == VwWhere(SubSeq(read, 1, looked), Shows)
    IN [rows |-> VwList([i \in DOMAIN page |-> Result(page[i])]),
        next |-> IF looked # 0 /\ looked < Len(read) THEN After(read[looked]) ELSE VwAbsent]

(***************************************************************************)
(* A document of relations (D5). A tuple is a record of the six fields of  *)
(* relation.rs, each that names a type or a relation a text: [ot, oid, rel, *)
(* st, sid, sr], object_type, object_id, relation, subject_type,          *)
(* subject_id and subject_relation. What a relation derives is a set of    *)
(* <<object, principal>>, a principal <<type, identity>>; the relations    *)
(* derived so far are a function r from <<object type, relation>>.         *)
(***************************************************************************)

VwEmptyText == VwText(<<>>)

\* The type of the subject that is every principal there is, "everyone", and that
\* principal (docs/adr/0194, the amendment of 2026-12-27, A3): a fact of it is one
\* of each viewer, and of no identity a viewer has.
VwEveryoneType == VwText(<<101, 118, 101, 114, 121, 111, 110, 101>>)
VwEveryone == <<VwEveryoneType, VwAbsent>>

\* Whether x is the identity everyone is written with, the zero or the empty
\* value of its type.
VwBlank(x) == x \in {VwInt(0), VwText(<<>>), VwBytes(<<>>)}

\* What r holds of the relation rel of objects of the type ot, none where
\* the document declares no such relation.
VwHeld(r, ot, rel) == IF <<ot, rel>> \in DOMAIN r THEN r[<<ot, rel>>] ELSE {}

\* The subjects of the relation rel of objects of the type ot that its tuples
\* name, a set of principals expanded through one of subjects, each
\* <<type, relation>>. A tuple that names everyone derives nothing here.
VwDirect(tuples, r, ot, rel, subjects) ==
    UNION {(IF t.sr = VwEmptyText
            THEN (IF t.st = VwEveryoneType THEN {} ELSE {<<t.oid, <<t.st, t.sid>> >>})
            ELSE IF <<t.st, t.sr>> \in subjects
                 THEN {<<t.oid, q[2]>> : q \in {q \in VwHeld(r, t.st, t.sr) : q[1] = t.sid}}
                 ELSE {})
           : t \in {t \in VwRange(tuples) : t.ot = ot /\ t.rel = rel}}

\* Everyone, of each object of the type ot a tuple of the relation rel says it
\* of: beside VwDirect where the rule admits it.
VwOpen(tuples, ot, rel) ==
    {<<t.oid, VwEveryone>> :
        t \in {t \in VwRange(tuples) : /\ t.ot = ot /\ t.rel = rel
                                       /\ t.st = VwEveryoneType /\ t.sr = VwEmptyText
                                       /\ VwBlank(t.sid)}}

\* The subjects of the relation other of the same object.
VwComputed(r, ot, other) == VwHeld(r, ot, other)

\* The subjects of the relation then of each object the tuples of rel on
\* this object name.
VwThrough(tuples, r, ot, rel, then) ==
    UNION {{<<t.oid, q[2]>> : q \in {q \in VwHeld(r, t.st, then) : q[1] = t.sid}}
           : t \in {t \in VwRange(tuples) : t.ot = ot /\ t.rel = rel /\ t.sr = VwEmptyText}}

\* Whether the principal who, a type and an identity, or everyone, stands in the
\* relation rel to the object of the type ot whose identity is object.
VwPrincipalStands(r, who, ot, object, rel) ==
    \/ <<object, who>> \in VwHeld(r, ot, rel)
    \/ <<object, VwEveryone>> \in VwHeld(r, ot, rel)

\* The objects of the type ot the principal who, or everyone, stands in the
\* relation rel to.
VwPrincipalStoodIn(r, who, ot, rel) ==
    {p[1] : p \in {p \in VwHeld(r, ot, rel) : p[2] \in {who, VwEveryone}}}

\* The two, of the principal of the type vt whose identity is the integer v.
VwStands(r, vt, v, ot, object, rel) == VwPrincipalStands(r, <<vt, VwInt(v)>>, ot, object, rel)
VwStoodIn(r, vt, v, ot, rel) == VwPrincipalStoodIn(r, <<vt, VwInt(v)>>, ot, rel)

=============================================================================
