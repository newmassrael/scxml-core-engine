---- MODULE HostCall ----
(***************************************************************************)
(* A call of the host (docs/adr/0156, D2: one module per construct of SCE, *)
(* beside AppendixD.tla, and the only definition the generator reads): the *)
(* meaning of an <sce:action>, the Custom Action Element of §scxml-G-7     *)
(* that docs/SCE_ACCEPTED_SUBSET.md defines in section 2.11, "Native host  *)
(* actions". The action names a host operation, and each <sce:arg> is an   *)
(* expression of the datamodel, evaluated when the action runs, in the     *)
(* document's order.                                                       *)
(*                                                                         *)
(* A call changes no value of the datamodel and puts nothing on any queue: *)
(* it is an output of the step that makes it, the operation's name and the *)
(* values of its arguments, appended in order to what the step did. Its    *)
(* effect attribute (duty or notice) says what the host owes the machine,  *)
(* which is the host's to keep and not the machine's, so a duty and a      *)
(* notice are one call here.                                               *)
(*                                                                         *)
(* Taken as given: the host the machine is constructed with takes every    *)
(* call, so no call raises error.execution, and an argument is a value of  *)
(* the datamodel's domain.                                                 *)
(***************************************************************************)
EXTENDS Sequences

\* One call: the operation by its name and its arguments' values, in order.
Call(name, args) == [op |-> name, args |-> args]

\* What a step that calls nothing told the host.
NoCalls == <<>>
====
