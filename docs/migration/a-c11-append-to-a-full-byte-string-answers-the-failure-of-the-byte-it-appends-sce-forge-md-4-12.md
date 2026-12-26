# A C11 append to a full byte string answers the failure of the byte it appends, SCE_FORGE.md 4.12

An `<sce:append>` of one byte to a byte string read, on C11 alone, whether the byte string had room before it computed
the byte. Where it was full and the byte's own expression failed, a read past the end of a byte string for one, the
algorithm answered `capacity-exceeded`, and every other lane the failure of the expression. C11 computes the byte first
now, as its append to a list does.

## Who it concerns

It concerns a C11 host that reads which failure a `may-fail` algorithm returning a byte string recorded. Whether such a
call fails, and what it writes where it does not, is as before.

## What to do

Nothing, unless the host tells `SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED` from the other failures of such an algorithm:
where both held, it now reads the one the byte's expression records.
