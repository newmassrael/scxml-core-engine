---------------------------- MODULE DurationLaws ----------------------------
(***************************************************************************)
(* The laws of Values.tla's IsDuration (docs/adr/0156, D17): a text is a   *)
(* time exactly where every lane's reader of a delay reads one. The cases  *)
(* are those every reader is held to (tests/durations/css2_time.json),     *)
(* each text written as its code points; a test of sce-build               *)
(* (the_duration_laws_read_every_case_of_the_shared_table) holds the two   *)
(* lists equal, case for case.                                             *)
(*                                                                         *)
(* The part, a constant that is TRUE in what Values.tla formalises, and    *)
(* that a run of this module takes out:                                    *)
(*   UnitNamed   a time names its unit, else a bare number is read too, as *)
(*               milliseconds, as some lanes read one before the table     *)
(*               held them together                                        *)
(***************************************************************************)
EXTENDS Values

CONSTANTS
    \* @type: Bool;
    UnitNamed

VARIABLE c     \* the case at hand

vars == <<c>>

\* Each case of tests/durations/css2_time.json: its name, its text as code
\* points, and whether every lane reads it as a time.
Cases == <<
    [name |-> "whole seconds", text |-> <<49, 115>>, time |-> TRUE],
    [name |-> "whole milliseconds", text |-> <<53, 48, 48, 109, 115>>, time |-> TRUE],
    [name |-> "a fraction of a second", text |-> <<48, 46, 53, 115>>, time |-> TRUE],
    [name |-> "a leading point", text |-> <<46, 53, 115>>, time |-> TRUE],
    [name |-> "exact decimal, not a float", text |-> <<49, 46, 48, 48, 53, 115>>, time |-> TRUE],
    [name |-> "a fraction of a millisecond is kept", text |-> <<49, 46, 53, 109, 115>>, time |-> TRUE],
    [name |-> "below a millisecond is kept", text |-> <<48, 46, 48, 48, 48, 53, 115>>, time |-> TRUE],
    [name |-> "a delay below a millisecond", text |-> <<48, 46, 51, 109, 115>>, time |-> TRUE],
    [name |-> "one microsecond", text |-> <<48, 46, 48, 48, 49, 109, 115>>, time |-> TRUE],
    [name |-> "a fraction of a microsecond rounds up", text |-> <<49, 46, 48, 48, 48, 53, 109, 115>>, time |-> TRUE],
    [name |-> "below a microsecond rounds up to one", text |-> <<48, 46, 48, 48, 48, 48, 48, 48, 49, 115>>, time |-> TRUE],
    [name |-> "zeros past a microsecond are exact", text |-> <<50, 46, 48, 48, 48, 48, 48, 48, 48, 48, 48, 115>>, time |-> TRUE],
    [name |-> "zero seconds", text |-> <<48, 115>>, time |-> TRUE],
    [name |-> "zero milliseconds", text |-> <<48, 109, 115>>, time |-> TRUE],
    [name |-> "zero past a microsecond is zero", text |-> <<48, 46, 48, 48, 48, 48, 48, 48, 48, 109, 115>>, time |-> TRUE],
    [name |-> "units are case-insensitive", text |-> <<49, 83>>, time |-> TRUE],
    [name |-> "units are case-insensitive, two letters", text |-> <<49, 48, 77, 115>>, time |-> TRUE],
    [name |-> "surrounding spaces", text |-> <<32, 50, 115, 32>>, time |-> TRUE],
    [name |-> "surrounding tab and newline", text |-> <<9, 50, 115, 10>>, time |-> TRUE],
    [name |-> "the largest delay", text |-> <<57, 50, 50, 51, 51, 55, 50, 48, 51, 54, 56, 53, 52, 46, 55, 55, 53, 56, 48, 55, 115>>, time |-> TRUE],
    [name |-> "a microsecond past the largest delay", text |-> <<57, 50, 50, 51, 51, 55, 50, 48, 51, 54, 56, 53, 52, 46, 55, 55, 53, 56, 48, 56, 115>>, time |-> FALSE],
    [name |-> "rounding up past the largest delay", text |-> <<57, 50, 50, 51, 51, 55, 50, 48, 51, 54, 56, 53, 52, 46, 55, 55, 53, 56, 48, 55, 49, 115>>, time |-> FALSE],
    [name |-> "a bare number has no unit", text |-> <<53>>, time |-> FALSE],
    [name |-> "a bare fraction has no unit", text |-> <<46, 53>>, time |-> FALSE],
    [name |-> "a space before the unit", text |-> <<50, 32, 115>>, time |-> FALSE],
    [name |-> "empty", text |-> <<>>, time |-> FALSE],
    [name |-> "only whitespace", text |-> <<32, 32, 32>>, time |-> FALSE],
    [name |-> "minutes are not a CSS2 time unit", text |-> <<49, 109, 105, 110>>, time |-> FALSE],
    [name |-> "hours are not a CSS2 time unit", text |-> <<49, 104>>, time |-> FALSE],
    [name |-> "a spelled-out unit", text |-> <<49, 115, 101, 99>>, time |-> FALSE],
    [name |-> "negative", text |-> <<45, 49, 115>>, time |-> FALSE],
    [name |-> "an explicit plus sign", text |-> <<43, 49, 115>>, time |-> FALSE],
    [name |-> "an exponent", text |-> <<49, 101, 51, 109, 115>>, time |-> FALSE],
    [name |-> "a trailing point", text |-> <<49, 46, 115>>, time |-> FALSE],
    [name |-> "a point and no digits", text |-> <<46, 115>>, time |-> FALSE],
    [name |-> "a unit and no number", text |-> <<115>>, time |-> FALSE],
    [name |-> "a doubled unit", text |-> <<49, 115, 115>>, time |-> FALSE],
    [name |-> "not a number", text |-> <<97, 98, 99>>, time |-> FALSE],
    [name |-> "infinity is not a number", text |-> <<73, 110, 102, 105, 110, 105, 116, 121, 115>>, time |-> FALSE],
    [name |-> "too large for a microsecond count", text |-> <<57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 57, 115>>, time |-> FALSE]
>>

Init == c \in DOMAIN Cases

Next == UNCHANGED vars

Spec == Init /\ [][Next]_vars

\* A text is read as a time exactly where every lane reads one.
ReadAsEveryLaneReads == IsDurationRead(Cases[c].text, UnitNamed) <=> Cases[c].time

=============================================================================
