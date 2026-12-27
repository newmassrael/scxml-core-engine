"""Run the pack's examples against the document somebody wrote.

This closes the loop. Until it existed the tool could say what a specification
failed to answer and whether a document's names were real, and nothing could
say whether the document BEHAVED. An author -- or a model writing on their
behalf -- wrote a document and got no verdict, so the only judge of correctness
was a subject-matter-specific harness living outside this package. A workflow
whose last step is "and hope" is not a workflow.

The materials were already here:

    the examples carry values, so they are a test suite
    the binding says which address feeds which input and receives which
        output, so marshalling needs no subject knowledge
    the product generates runnable code from the document

So verification is those three composed, and it stays domain-free for the same
reason every other check here does: the binding is the only thing that knows
what anything means, and it is data the caller supplied.

⚠ What this REFUSES to do is as important as what it does. A document whose
kind it cannot drive, an input rule it cannot evaluate, a case that needs a
previous round -- each is reported as a thing it could not judge, never as a
pass. A verifier that silently skips what it does not understand reports a
clean run for a document it never executed.
"""

from __future__ import annotations

import contextlib
import dataclasses
import hashlib
import itertools
import json
import math
import pathlib
import re
import sys
import tempfile
import xml.etree.ElementTree as ET
from dataclasses import dataclass, field
from types import SimpleNamespace

from . import delivery, landing, process, sandbox
from .check import (STATECHART_KINDS, Finding, activation_in_force, activation_unsaid,
                    addresses_of, clock_refusals, closed_value_refusals, driving_refusals,
                    imports_of, read_binding)
from .errors import AuthoringError, GeneratorUnavailable, VerifyError
# ⚠ Re-exported, not defined here. Generated code is imported, and a design's
# machine started, only in a process of its own (`sandbox`, `worker`); what
# `verify` keeps is the names its callers and tests have always imported from it.
from .lowering import SendRecorder  # noqa: F401
from .lowering import default_runtime as _default_runtime  # noqa: F401
from .lowering import generated_module_of  # noqa: F401
from .lowering import host_names as _host_names_of
from .lowering import load  # noqa: F401
# The ceiling on the instants one move of time may stop at. `lowering`'s, because a
# scenario and a comparison walk time by the same rule; the name stays here so a
# test can play under a smaller one.
from .lowering import MAX_TIME_STOPS
from .pack import Pack

# The kinds whose generated shape is one function per output, taking the
# document's inputs by name. Everything else -- a statechart, an observer that
# emits events, a procedure -- has a different calling convention, and guessing
# at it would produce a verdict about something that was never run.
CALLABLE_KINDS = frozenset({"transform", "lookup", "condition", "interpolation"})

# The one backend this can DRIVE, which is a different list from the ones the
# product can EMIT.
#
# ⚠ Python is here because its generated form is importable into this process
# and its runtime is a package this process can reach: the document becomes an
# object, and driving it is calling methods. Every other backend the product
# emits is a build and a separate process, so driving one needs three things
# that do not exist yet -- a build step per language, a host program that
# stands up the engine and registers what a verifier registers, and a wire
# carrying each case's inputs in and each reading out.
#
# ⚠⚠ What that costs is stated rather than hidden: a pass here is a pass for
# the PYTHON lowering, and most of this product ships as C++. The backend
# parity suite compares what the six emitters WRITE, byte for byte, which is a
# different claim from how they BEHAVE under these cases. Nothing in this tree
# makes the second claim, so the verdict carries the backend it is about.
DRIVEN_BACKENDS = frozenset({"python"})

SCE_NS = "{http://sce.dev/ext}"


class RunLost(VerifyError):
    """From here on the machine's configuration is not the design's, or is not
    known. Unlike a VerifyError it is not about one case: every case after it is
    withheld, because the cases share one run."""


class ClockLost(RunLost):
    """A deadline fell inside the time a record knows only as a window, so the
    machine's configuration from there on is not known."""


class ClockFork(ClockLost):
    """A deadline fell inside a time a record knows only as a window, and the play has no choice
    left for it: the run can be played again once for each way it could have gone
    (`_explore_the_clock`). Where no one is exploring, it is the `ClockLost` it extends."""

    def __init__(self, message: str, index: int):
        super().__init__(message)
        self.index = index


class RunStopped(RunLost):
    """The engine stopped a macrostep that would not end, or raised an error no
    state answered (`lowering.stopped_run`), so what the machine does from there
    is not what its document says, however ordinary it looks."""


#: How long the product's generator may take on one document. It is a program
#: this tree builds and trusts to end, so this is a backstop for a defect and
#: not a budget; a document that needs more than ten minutes is not an
#: authoring document.
CODEGEN_SECONDS = 600

#: The exit statuses the generator's contract has (SCE_ERROR_CONTRACT.md §6, the table that
#: `sce-build/tests/exit_status_contract.rs` reads). A status outside it is the program failing,
#: not a judgment of the document: a Rust panic ends in 101, and a signal is a negative number.
#: The table's 15, 16 and 17 are left out on purpose: with them a formal judge says it judged
#: nothing, for want of a tool, of memory or of time, which is no judgment of a document either.
CONTRACT_STATUSES = frozenset({0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 20})

#: How much of what the generator wrote is carried in the sentence that says it failed.
FAILED_TAIL_CHARS = 600


def _generator_run(argv: list, cwd=None):
    """Run the product's generator through the one place this package starts a
    program, with a clock. A generator that does not end is an answer, not a
    hang.

    ⚠ A generator that ENDS outside its contract is not an answer about the document either.
    Left to the callers it came back as `refused`, with the panic's lines as `unparsed`
    diagnostics, and a model that was told its document was refused rewrote it for eighty minutes
    against a generator that could not find its templates."""
    try:
        run = process.run(argv, cwd=cwd, timeout=CODEGEN_SECONDS)
    except process.ProcessTimeout as exc:
        raise VerifyError(f"the code generator did not answer: {exc}") from exc
    if run.returncode not in CONTRACT_STATUSES:
        said = (run.stderr.strip() or run.stdout.strip())[-FAILED_TAIL_CHARS:]
        raise GeneratorUnavailable(
            f"the code generator failed with status {run.returncode}, with which it judges no "
            f"document, so it judged nothing about this one and no change to the document "
            f"puts this right. What it wrote ends: {said}")
    return run


def _host_names(module, part: str) -> dict:
    """The names the generated module gives one part of the document's
    surface, keyed by the id the document wrote (`lowering.host_names`).

    `module` is a handle to a module in the process that plays the design; the
    table it publishes is plain data and comes across whole."""
    return _host_names_of(module, part)


@dataclass
class CaseResult:
    name: str
    failures: list[tuple[str, object, object]] = field(default_factory=list)
    unchecked: list[str] = field(default_factory=list)
    # ⚠ Why THIS case could not be driven, when the rest could. It is kept per
    # case rather than ending the run: one case whose inputs are incomplete
    # used to abort everything, turning "four of forty-two cannot be judged"
    # into "nothing can be judged". A refusal belongs to the smallest thing it
    # is actually about.
    refusal: str = ""
    # ⚠ Positions whose value depends on an input the binding leaves
    # UNRESOLVED. The case was run under every value that input could take,
    # and these came out different -- so no answer is claimed for them. They
    # are neither a pass nor a failure: the document may be right, and what it
    # is right ABOUT is still being asked of whoever knows the address.
    undetermined: list[str] = field(default_factory=list)
    # ⚠ Positions the binding WRITES, that this case expects, and that this
    # round wrote nothing at -- a `hold_last` with nothing held yet, a `when`
    # field for a value that did not come. What such a position reads is what
    # it held before, which this run does not know, so they are not a pass.
    # Unlike `unchecked`, which is a position no rule of this binding claims
    # (another document's, or none): that one is reported, and completeness
    # across documents is `coverage`'s question.
    unwritten: list[str] = field(default_factory=list)
    # Positions the document's own value was compared at -- agreeing or not,
    # and never one only a record's planted value stood at. What a guess is
    # credited or blamed by (`CaseJudge.attribute`).
    compared: list[str] = field(default_factory=list)
    # ⚠ What the document did in the round this case ran, kept ONLY when the caller asked to see
    # this case (`explain`): the inputs the binding handed it, every value it returned, and what
    # it kept afterwards -- for a statechart, the events it was handed, the sends it made and the
    # states active afterwards (`_shown_statechart`). A failure says what was expected and what was written at one position;
    # it cannot say WHY, and the why lives in the values in between, which an author cannot see
    # from outside the document. Empty for every case nobody asked about.
    shown: dict = field(default_factory=dict)

    @property
    def judged(self) -> bool:
        return not self.refusal

    @property
    def passed(self) -> bool:
        return self.judged and not self.failures


@dataclass
class Verification:
    """What running the examples said, or why they could not be run."""

    refusal: str = ""
    # Which lowering of the document was actually run. ⚠ Carried on the
    # verdict rather than assumed by its reader: "every case passed" is a
    # statement about one backend, and the one driven here is not usually the
    # one a product ships. A reader told only the result supplies the rest of
    # the sentence themselves, and supplies it wrongly.
    backend: str = ""
    results: list[CaseResult] = field(default_factory=list)
    # Addresses the examples expect that the binding never writes. Reported
    # separately from a failure: nothing was computed wrongly, the document
    # simply has nothing to say there.
    unbound: list[str] = field(default_factory=list)
    # ⚠ THE OTHER HALF OF `unbound`, AND THE ONE A PASS NEEDS. Positions the
    # document writes that NO case ever expects. Nothing failed there because
    # nothing looked: "every case passed" is a statement about the cases, and
    # without this figure a reader supplies the rest of the sentence
    # themselves. A run that judged two of nine outputs and a run that judged
    # nine of nine print the same line otherwise, and the difference between
    # them is the whole value of running anything.
    unasserted: list[str] = field(default_factory=list)
    # Inputs whose value this run REMEMBERED on the host's behalf, by the
    # binding's own `previous_of` / `state_of`.
    #
    # ⚠ THE RUN IS NOT THE PRODUCT, AND THIS IS WHERE THE TWO DIFFER. A
    # document asking for a previous round is asking something OUTSIDE it to
    # keep one: the generated code takes this round's inputs and nothing else,
    # so in production the caller has to hold these between calls. Here the
    # verifier holds them, quietly and for free.
    #
    # ⚠⚠ Quietly is the problem. A pass with this list non-empty says the
    # document behaves GIVEN a memory nobody has yet agreed to keep, and a
    # reader not told about it reads an unconditional pass. That is the same
    # shape this package already refuses elsewhere -- a document declaring
    # itself a pure computation while something else remembers for it -- and
    # the verifier was doing it to its own reader.
    host_memory: list[str] = field(default_factory=list)
    # Preconditions the PACK reads by assumption, to the reading and the
    # reason it gives: {phrase: {"expression": ..., "reason": ...}}.
    #
    # ⚠ A pass is conditional on every one of these, and nothing a case does
    # can move them: a condition read as a constant is not in the document at
    # all, so a right reading and a wrong one pass identically. That is the
    # one kind of wrong a run cannot catch, which is why the run has to say
    # it rests on it.
    #
    # ⚠ Every assumption the pack makes, not only the ones this document
    # relies on. Which phrases the prose actually writes is `questions`'
    # answer -- only the prose says, and this run is not handed it. Listing
    # fewer than the pack holds would be a guess about a text nobody read.
    assumed_preconditions: dict = field(default_factory=dict)
    # ⚠ Failing addresses whose value the DOCUMENT marks `sce:assumed`, to the
    # reason its author wrote. An assumption compiles, so nothing downstream
    # ever mentioned it again and a case refuting one read as "your document
    # is wrong" -- when the author had already written down that this exact
    # value was a guess. Naming it turns the report into the one sentence
    # worth having: the guess you recorded is the thing that failed.
    refuted: dict = field(default_factory=dict)
    # Every recorded guess of the document and binding, with the cases that
    # agreed with it and the ones that refuted it: {key: Assumption}. The
    # superset of `refuted`, and what `gaps` reports from.
    assumptions: dict = field(default_factory=dict)
    # Inputs the binding declares UNRESOLVED, to the reason its author gave.
    #
    # ⚠ They used to stop the whole run, and that made honesty the expensive
    # choice: writing "nobody has told me which address this is" cost every
    # case of the component, while writing a plausible address cost nothing
    # and passed. Measured 2026-09-22 across thirty documents written from
    # prose, the unresolved key was used zero times -- and a plausible wrong
    # address is invisible, which is the whole reason the key exists.
    #
    # So the run no longer invents a value and no longer refuses. It asks the
    # only question that needs no value: does the answer change with it? Each
    # such input is boolean, so every case is run under both, and only the
    # positions that come out different are withheld. Printed whenever
    # non-empty, with how much it blocked -- a declared unknown that blocks
    # everything should be as visible as one that blocks nothing.
    #
    # A statechart asks the same question another way, because its cases share
    # one run and two answers to one case would be two machines for every case
    # after it: an unresolved input there is an EVENT nobody can say was sent,
    # and the run is judged for as long as no active state could act on it.
    # See `verify_statechart`.
    unresolved: dict = field(default_factory=dict)
    # Outputs the DOCUMENT leaves `sce:unresolved`, and every output that reads
    # one, to why. They are built with a placeholder so the rest can run, and
    # no position any of them writes is judged. The document itself is
    # untouched and its shipping build still refuses.
    unresolved_outputs: dict = field(default_factory=dict)
    # Outputs the BINDING leaves `unresolved` -- nobody has said which address
    # they reach -- to the reason. Not the same question as the one above:
    # there the document has not decided a VALUE, here the binding has not
    # placed one. Every position the examples read that no named rule writes
    # may be where one of these lands, and none of those is judged.
    unaddressed_outputs: dict = field(default_factory=dict)

    @property
    def undetermined(self) -> int:
        return sum(len(r.undetermined) for r in self.results)

    @property
    def still_open(self) -> int:
        """How many values the binding or the document leaves undecided.

        ⚠ The one count a caller gates on. Summing the fields at each call
        site is how an open output came to exit green: the status read two of
        the three and nothing said a third existed.
        """
        return (len(self.unresolved) + len(self.unresolved_outputs)
                + len(self.unaddressed_outputs))

    @property
    def ran(self) -> bool:
        return not self.refusal

    @property
    def passed(self) -> int:
        return sum(1 for r in self.results if r.passed)

    @property
    def failed(self) -> int:
        return sum(1 for r in self.results if r.judged and not r.passed)

    @property
    def unjudged(self) -> int:
        return sum(1 for r in self.results if not r.judged)

    @property
    def passed_short(self) -> int:
        """Cases counted as passed that did not look at every position the record expects.

        ⚠ A case is refused only when NOTHING was compared; one whose other position agreed
        passes, and the position no rule of the binding writes is a `----` line. Over a document
        that leaves a whole output out (an actuator it was given no address for) this made
        "every case passed" true and the component wrong: forty cases over four components,
        measured 2026-10-06, all of which the host's own tests then failed. The count stands
        beside the passes and never inside either side of them."""
        return sum(1 for r in self.results if r.passed and r.unchecked)


# ------------------------------------------------------------------ the code


@dataclass
class Build:
    """What the product said when it built the document.

    ⚠ The manifest used to be discarded on success, and it is the only place
    that answers two questions a driver cannot answer for itself: which
    `<send type>` the document executes, and whether it needs a scheduler to
    reach its own delayed acts. Reading them off the binding instead would
    ask the dictionary about the document.
    """

    refusal: str = ""
    manifest: dict = field(default_factory=dict)
    # The types this build was TOLD the host serves. ⚠ Kept rather than
    # re-derived, because the manifest stops naming them once it is told: the
    # declaration is exactly what makes the cause disappear. Deriving the
    # registration list from the manifest of the build that can be run
    # therefore registers nothing at all.
    declared: tuple = ()

    @property
    def unreachable(self) -> tuple[str, ...]:
        """Processor types the document sends to and this build cannot serve.

        ⚠ W3C SCXML 6.2.5: such a send compiles to a runtime
        `error.execution`, so a machine driven here takes its transitions and
        reaches nobody. Empty is the only state worth running.
        """
        seen = {}
        for cause in self.manifest.get("host_processor_causes") or ():
            kind = cause.get("processor_type")
            if kind:
                seen[kind] = True
        return tuple(seen)

    @property
    def needs_event_scheduler(self) -> bool:
        return bool(self.manifest.get("needs_event_scheduler"))

    def unreadable(self, var: str) -> dict | None:
        """Why the build emitted no typed reader for `var`, if it said.

        W3C SCXML 5.3: the generator publishes each typed `<data>` it left
        without a reader in `unreadable_variables`, with the reason — a
        keyword no backend's escape reaches, a member the generated type
        already carries, two ids that fold together. Quoting it is the
        difference between "this output cannot be read" and why.
        """
        for record in self.manifest.get("unreadable_variables") or ():
            if record.get("var") == var:
                return record
        return None

    @property
    def holder(self) -> dict | None:
        """The object the document keeps its `previous()` values in, by the
        names the product gave it -- or None, when the document is pure
        functions and each output is called on its own.

        ⚠ Read from the manifest, not from the document. Whether a transform
        keeps state is the product's decision, taken while it rendered, and
        the manifest reports that decision with the names to call. Scanning
        the XML for `previous(` here would be a second answer to the same
        question, free to disagree with the first.
        """
        return self.manifest.get("holder") or None

    @property
    def surface(self) -> dict | None:
        """What the statechart presents to the outside, by the names the product
        read off it: the events a caller can deliver, the events it sends out of
        the session, its states and its data (`design_surface::Surface`).

        ⚠ Read from the manifest and copied on as it is, never rebuilt from the
        document here. Which events a caller can deliver is the analyzer's answer
        (W3C SCXML 3.12.1 matching, what the machine gives itself on its internal
        queue), and a second answer written in this package would be free to
        disagree. None when the run was not one statechart."""
        return self.manifest.get("surface") or None


def generate(document: pathlib.Path, codegen: pathlib.Path,
             into: pathlib.Path, backend: str = "python",
             serves: tuple[str, ...] = ()) -> Build:
    """Build the document, declaring whatever host processors it sends to.

    ⚠ TWO PASSES, and it is the product's own handshake rather than a way
    around one. A `<send type="x">` compiles to a runtime `error.execution`
    until the build is told the host serves `x`; with `--host-processor x` the
    same site compiles to a dispatch, and the manifest's cause for it
    disappears. So the first pass is how the types become known and the second
    is how they become reachable. Driven without it, a machine took its
    transitions, sent nothing anybody could receive, and every case read the
    resting value -- a full run, judged, and about a document nobody could
    hear.

    `serves` are types the caller already knows the host serves, declared in
    the first pass. The Python lowering refuses a send that names a target as
    well as a type unless the type is declared, so the first pass of such a
    document ends in that refusal and never reaches the manifest that would
    have named the type. An interface that says where each output leaves
    (`via`) is how a caller knows the type before it builds.
    """
    build = _emit(document, codegen, into, serves, backend)
    if build.refusal or not build.unreachable:
        build.declared = tuple(serves)
        return build
    declared = tuple(dict.fromkeys((*serves, *build.unreachable)))
    build = _emit(document, codegen, into, declared, backend)
    if build.refusal:
        return build
    if build.unreachable:
        # The declaration is what makes a cause disappear, so one that
        # survives it names a type this pass did not reach.
        return Build(refusal=(
            f"{document.name} still sends to "
            f"{', '.join(build.unreachable)} after the build was told about "
            f"{', '.join(declared)}. Running it would drive a machine whose "
            f"sends raise error.execution instead of reaching anybody."))
    build.declared = declared
    return build


def generate_companions(documents, codegen: pathlib.Path, into: pathlib.Path,
                        backend: str = "python", serves: tuple[str, ...] = ()) -> str:
    """Build the rest of a design beside its own module, and say why not if one
    will not build: `""`, or the refusal naming the document.

    A statechart that starts a child session (`<invoke src>`) imports the child's
    module when it starts it, and a design is the documents the owner handed over
    together: the statechart first, and the others it uses. Only the first was
    built, so the child was never there and the parent died starting it. Every
    other document is built into the same directory, the way the generator expects
    a design's modules to sit.

    ⚠ A refusal of ANY of them is the design's. These are documents the owner
    handed over as part of it, the driver's claim is about the Python lowering of
    all of them, and one that cannot be lowered is a design that cannot be played
    as handed over. The product's own words follow the document's name."""
    for document in documents:
        built = generate(pathlib.Path(document), codegen, into, backend, serves)
        if built.refusal:
            return f"{pathlib.Path(document).name} could not be built: {built.refusal}"
    return ""


def _emit(document: pathlib.Path, codegen: pathlib.Path, into: pathlib.Path,
          host_processors, backend: str) -> Build:
    """One run of the generator. Its refusal, or its manifest.

    ⚠ The product's own words are passed through untouched. A document with an
    open decision in it is refused here BY THE PRODUCT, and that refusal names
    the placeholder and the reason the author wrote for it -- which is exactly
    the feedback the author needs. Re-phrasing it would lose the reason.
    """
    if not codegen.exists():
        raise GeneratorUnavailable(
            f"{codegen}: the code generator is not there, so no document can "
            f"be run. Build it, or name another with --codegen.")
    argv = [str(codegen), "generate", str(document), "-o", str(into),
            "-l", backend]
    for kind in host_processors:
        argv += ["--host-processor", kind]
    run = _generator_run(argv)
    if run.returncode != 0:
        return Build(refusal=(run.stderr.strip() or run.stdout.strip()
                              or f"the code generator refused with status "
                                 f"{run.returncode}"))
    # ⚠ One JSON object on one line is what the generator promises, and a
    # driver that could not parse it used to carry on with an empty manifest
    # -- registering no processor and reporting the error run that followed as
    # the document's behaviour. It is a refusal instead.
    for line in reversed(run.stdout.strip().splitlines()):
        try:
            return Build(manifest=json.loads(line))
        except json.JSONDecodeError:
            continue
    return Build(refusal=(
        f"the code generator built {document.name} and printed no manifest, "
        f"so nothing says which host processors the document sends to"))


# The value a VERIFICATION build gives an output its author left
# `sce:unresolved`, by the start of its declared type. It is never read: every
# position such an output writes, and every output whose expression mentions
# it, is withheld from the verdict. It exists only so the rest can be built.
# A type not listed here keeps the product's own refusal -- a placeholder
# nobody is sure compiles would turn a clear refusal into a confusing one.
_PLACEHOLDERS = (("bool", "false"), ("int", "0"), ("uint", "0"),
                 ("float", "0"), ("double", "0"))


def verification_source(document: pathlib.Path, declared,
                        scratch: pathlib.Path) -> pathlib.Path:
    """The document to BUILD for a verification run.

    ⚠ The product refuses to build a document holding an open decision, and
    for SHIPPING that is exactly right -- a value nobody has decided cannot be
    shipped. But the refusal used to end the verification too, which
    made declaring an unknown cost every case: measured 2026-09-22, five
    documents written from prose left the same one value open, and all five
    lost verification entirely although their decision logic, checked by hand,
    was as right as the documents that had guessed. That is the incentive the
    binding's `unresolved` had until the same day, one layer down.

    So verification builds a COPY in which each open output carries a
    placeholder, and then withholds everything that placeholder could reach.
    The author's document is not changed and the shipping build still refuses.

    Returns the document itself -- to be refused by the product in its own
    words -- whenever the copy cannot be made safely: an open decision that is
    not a datamodel output, or one of a type this has no placeholder for.
    """
    if not declared.unresolved:
        return document
    text = document.read_text(encoding="utf-8")
    placed = 0

    def placeholder(match: re.Match) -> str:
        nonlocal placed
        tag = match.group(0)
        ident = re.search(r'\bid="([^"]+)"', tag)
        if not ident or ident.group(1) not in declared.unresolved:
            return tag
        if re.search(r'\sexpr="', tag):
            placed += 1
            return tag
        kind = (re.search(r'\bsce:type="([^"]+)"', tag) or [None, ""])[1]
        value = next((v for prefix, v in _PLACEHOLDERS if kind.startswith(prefix)),
                     None)
        if value is None and kind.startswith("enum:"):
            # An enumeration of the document's own stands in by its first variant, written
            # by name as any value of it is. ⚠ It had no placeholder, so an open output
            # declared the way a closed set is declared lost the whole verification.
            variants = declared.enums.get(kind[len("enum:"):]) or {}
            value = next((f"{kind[len('enum:'):]}.{name}" for name in variants), None)
        if value is None:
            return tag
        placed += 1
        return tag.replace("<data", f'<data expr="{value}"', 1)

    copy = re.sub(r"<data\b[^>]*>", placeholder, text, flags=re.S)
    # ⚠ Counted against EVERY open marker in the text, not only the declared
    # outputs: a marker on a state or a transition is an open decision this
    # copy cannot withhold, and building around it would claim a verdict
    # about a machine nobody has finished.
    # Counted with comments stripped: an author explaining a marker in a
    # comment is not a second marker.
    markers = re.sub(r"<!--.*?-->", "", copy, flags=re.S).count('sce:unresolved="')
    if placed != len(declared.unresolved) or placed != markers:
        return document
    target = scratch / document.name
    target.write_text(imports_made_absolute(copy, document), encoding="utf-8")
    return target


def imports_made_absolute(text: str, original: pathlib.Path) -> str:
    """A document's text with every import it names made absolute against
    the ORIGINAL's directory -- where the generator would have resolved it --
    so a copy written anywhere else still finds them."""
    base = original.resolve().parent

    def absolute(match: re.Match) -> str:
        return re.sub(r'\bsrc="([^"]+)"',
                      lambda m: f'src="{(base / m.group(1)).resolve()}"',
                      match.group(0))

    return re.sub(r"<sce:import\b[^>]*>", absolute, text, flags=re.S)


def assumption_behind(writer: str | None, declared, binding: dict) -> str:
    """What a failure at a position `writer` writes rests on, if its author
    wrote it down as a guess: the document's `sce:assumed` first, then the
    binding's `assumed` on that output's rule, then on any input it reads.

    ⚠ The binding half is new. A decision made in the binding -- reading a
    number's absence as 0, choosing a symbol for a platform default -- could
    only be written in `note`, which nothing reads, so a case refuting it read
    as "the document is wrong". Walked over the same `reads` graph the
    document's own assumptions are, because the input a guess sits on is
    usually a step upstream of the value that failed.
    """
    key = assumption_key_behind(writer, declared, binding)
    if not key:
        return ""
    source, _, subject = key.partition(":")
    if source == "document":
        return declared.assumed[subject]
    kind, _, name = subject.partition(":")
    rule = (binding.get(f"{kind}s") or {}).get(name) or {}
    return f"the binding's rule for {name}: {rule['assumed']}"


def assumption_key_behind(writer: str | None, declared, binding: dict) -> str:
    """Which recorded guess a position `writer` writes rests on, as the key
    `recorded_assumptions` files it under -- or "" when it rests on none.

    The first of `assumption_keys_behind`, which is the one a failure message
    names."""
    keys = assumption_keys_behind(writer, declared, binding)
    return keys[0] if keys else ""


def assumption_keys_behind(writer: str | None, declared, binding: dict) -> list:
    """EVERY recorded guess a position `writer` writes rests on, nearest
    first: the document's, then the binding's rule for that output, then the
    binding's rules for the inputs it reads.

    ⚠ All of them, for the gap report. A document's guess and the binding's
    guess about the same output are two decisions -- which value, and which
    platform symbol it lands as -- and crediting only the nearest left the
    other listed as never compared while every case compared it.

    The one walk both the failure message (`assumption_behind`) and the
    attribution use, so a guess cannot be blamed by one and credited by the
    other."""
    if not writer:
        return []
    keys = []
    inputs = binding.get("inputs") or {}
    rule = (binding.get("outputs") or {}).get(writer) or {}
    seen, stack = set(), [writer]
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        if current in declared.assumed:
            keys.append(f"document:{current}")
        stack.extend(declared.reads.get(current, ()))
    # The document's walk above visits nearest first; the binding's rules
    # come after it, the output's own before its inputs', as they always did.
    if rule.get("assumed"):
        keys.append(f"binding:output:{writer}")
    seen, stack = set(), [writer]
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        if (inputs.get(current) or {}).get("assumed"):
            keys.append(f"binding:input:{current}")
        stack.extend(declared.reads.get(current, ()))
    return keys


@dataclass
class Assumption:
    """One thing an author had to decide because the specification did not.

    ⚠ This is the gap report's unit, and the reason it is not just
    `refuted`: a guess the cases CONTRADICT is a gap in the specification
    that the product's tests already answer, a guess they AGREE with is a gap
    the specification should close by saying so, and a guess no case ever
    compared is a gap nobody has checked at all -- the most dangerous of the
    three, and the one a pass says nothing about. `refuted` names only the
    first; a reader of "all passed" was left to assume the other two away.
    """

    key: str
    source: str            # "document" | "binding"
    subject: str           # the identifier or rule name that carries it
    marker: str            # the author's handle for it, when one was written
    reason: str
    # The positions the binding writes whose value rests on this guess --
    # what a reader goes and finds in the specification.
    positions: list = field(default_factory=list)
    # Case names in which a position resting on this guess agreed.
    held_in: list = field(default_factory=list)
    # (case, address, expected, got) where a position resting on THIS guess
    # ALONE failed: the case contradicts it and nothing else.
    refuted_by: list = field(default_factory=list)
    # (case, address, expected, got, the other guesses) where a position
    # resting on this guess AND others failed.
    #
    # ⚠ Not a refutation. A wrong value at a position that three guesses
    # decide between them says at least one of the three is wrong, not that
    # each is. Blaming every one of them was measured 2026-09-27: one
    # component's report came back thirteen guesses refuted and none held,
    # the same two cases blaming a dozen guesses on one output's path --
    # a report that tells its reader to rewrite a dozen places in the text
    # when the cases pin down at most a few.
    implicated_by: list = field(default_factory=list)
    # The values its author weighed (`sce:assumed-candidates`), for a
    # document's guess -- empty where none were written down.
    candidates: tuple = ()
    # False for a mark written on an element that holds no value to run (a state, a region):
    # no output's value rests on it, so no case can blame it and no alternative can be put in
    # its place. It is still recorded, and said to be unplaced rather than dropped.
    placed: bool = True
    # A decision REGION (`check.Mark.region`): no value rests on it, but its alternatives can be
    # run. Its status stays `unexplored` until `counterfactual` has run them.
    region: bool = False

    @property
    def status(self) -> str:
        if not self.placed:
            return "unexplored" if self.region else "unplaced"
        if self.refuted_by:
            return "refuted"
        if self.implicated_by:
            return "implicated"
        return "held" if self.held_in else "untested"


def mark_key(mark) -> str:
    """The key a mark that no value rests on is filed under: its element and id, and its handle.
    One place, because `counterfactual` finds a decision region again by it."""
    return f"document:{f'{mark.element} {mark.ident}'.strip()}#{mark.marker}"


def recorded_assumptions(declared, binding: dict) -> dict:
    """Every recorded guess of this document and binding, keyed as
    `assumption_key_behind` names them, none of them attributed yet.

    ⚠ Every mark the document carries, not only the `<data>` ones. A guess is attributed through
    the values that read it (`assumption_keys_behind`), and a mark on a state or a region has none,
    so it can never be refuted or held -- which is not a reason to leave it out. Left out, a guess
    written there read, in the report, exactly like a specification with no guess in it: measured
    2026-10-10 over five writers' documents, three put the reading of one picture on a state or a
    region, and the report named none of them."""
    found = {}
    for ident, reason in sorted((declared.assumed if declared else {}).items()):
        found[f"document:{ident}"] = Assumption(
            key=f"document:{ident}", source="document", subject=ident,
            marker=declared.assumed_marker.get(ident, ""), reason=reason,
            candidates=(declared.assumed_candidates.get(ident) or ((), ""))[0])
    for mark in (declared.marks if declared else ()):
        if declared.is_placed(mark):
            continue
        subject = f"{mark.element} {mark.ident}".strip()
        key = mark_key(mark)
        found[key] = Assumption(
            key=key, source="document", subject=subject, marker=mark.marker,
            reason=mark.reason, candidates=mark.candidates, placed=False, region=mark.region)
    for kind in ("input", "output"):
        for name, rule in sorted((binding.get(f"{kind}s") or {}).items()):
            if (rule or {}).get("assumed"):
                found[f"binding:{kind}:{name}"] = Assumption(
                    key=f"binding:{kind}:{name}", source="binding",
                    subject=f"{kind} {name}", marker="", reason=rule["assumed"])
    return found


def withheld_outputs(declared) -> dict:
    """Every output a verdict may not rest on: {output: why}.

    The ones the author left open, and -- transitively -- every output whose
    expression mentions one of them, since its value was computed from the
    placeholder.
    """
    why = {name: reason for name, reason in declared.unresolved.items()}
    grew = True
    while grew:
        grew = False
        for name, mentions in declared.reads.items():
            if name in why:
                continue
            upstream = sorted(mentions & set(why))
            if upstream:
                why[name] = f"reads {', '.join(upstream)}, which is unresolved"
                grew = True
    return why


def validate_scxml(document: pathlib.Path,
                   codegen: pathlib.Path | None = None, *,
                   profile: pathlib.Path | None = None,
                   cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Run the product's SCXML check without a pack or binding.

    Returns `(report, refusal)`, exactly one of them non-empty, each the
    same JSON object: `verdict` (`accepted` / `refused`), the generator's
    `manifest` (null on a refusal), and every `diagnostics` record it wrote.

    `profile` is the owner's authoring profile (`--profile`): a statechart
    that is valid and is not what the profile asks for is refused as a
    `profile/*` record, and an accepted manifest names the profile by digest.
    ⚠ Passed through, never read here: the product is the only reader of a
    profile, so a setting it adds reaches this tool with no edit to it. Left
    out, the check judges nothing the owner asked for, and the manifest
    carries no `profile` to say so.

    Keep generator access in this module, through ``_generator_run`` as for
    ``pseudo_page``; starting a program is ``process``'s alone. The MCP
    adapter returns the generator's report or refusal without interpreting it
    as a judgment about whether the document matches its prose specification.

    ⚠ `--lint`, always. The design-time lints are off in the product only
    because the W3C conformance corpus declares unreachable states on
    purpose (docs/SCE_ACCEPTED_SUBSET.md, "Design-time lints are opt-in");
    a caller of this tool is an author, with no such excuse, and without
    the flag an orphan state or a sibling missing a handler passed here as
    `accepted`.

    ⚠ `--error-format=json`, so a caller gets every record as data instead
    of the first line of prose. The product reports every lint finding in
    one run, and a record can accompany an ACCEPTED run too
    (SCE_ERROR_CONTRACT.md §1: records, exit 0, manifest) — reading only a
    refusal's stderr would drop those.
    """
    report, refusal = _product_answer(
        ["check", str(document), "--lint", *_profile_args(profile)], codegen,
        answer="manifest", read=_json_line, verdicts=("accepted", "refused"), cwd=cwd)
    return (_with_open_matters(report), "") if report else (report, refusal)


def _profile_args(profile: pathlib.Path | None) -> list[str]:
    """`--profile` for the owner's authoring profile, as every route that
    judges a design takes it; nothing when there is none."""
    return [] if profile is None else ["--profile", str(profile)]


def open_matters(manifest: dict) -> list[str]:
    """What an accepted run still leaves to a person: the sentences of the
    manifest's `open`, in its order, and nothing this module wrote.

    `accepted` says the product found nothing to refuse. It does not say the
    document is finished: a draft that left a count `sce:unresolved`, and
    one that sent an output to `#_parent` with no parent to receive it, are
    both `accepted`, and an owner reading only the verdict sees a finished
    design.

    ⚠ Relayed, not derived. This function used to write the sentences from
    the manifest's `unresolved`, `needs_parent` and `needs_host_processor`,
    and the acceptance report wrote them again in Rust: two authors of one
    answer. The product writes them once (`sce-build/crates/emit/src/open_matters.rs`),
    publishes them as `open`, and the report and the acceptance record say
    the same words, so a manifest that carries none yields none here.
    """
    return [matter["message"] for matter in manifest.get("open") or []]


def product_findings_of_binding(binding_path: pathlib.Path,
                                codegen: pathlib.Path | None = None) -> tuple[list[Finding], str]:
    """`product_findings` of the document a binding names."""
    binding_path = pathlib.Path(binding_path)
    document = (binding_path.parent / read_binding(binding_path)["document"]).resolve()
    return product_findings(document, codegen)


def product_findings(document: pathlib.Path,
                     codegen: pathlib.Path | None = None) -> tuple[list[Finding], str]:
    """What the product itself refuses in a document, as findings of `check`, and a notice
    when the product could not be asked.

    `check` judges a binding against a pack, in this package. The product judges the document
    -- its structure, and the design-time lints (`check --lint`, as `validate_scxml` runs it)
    -- and a writer who is told only the first cannot know the second exists: a document
    armed a ten-second wait as `delay="10000"`, `check` said "0 refusals", and the product's
    lint, run by a tool the writer was not told to call, would have refused it (measured
    2026-10-12, a Qwen draft of `Washer_Low_Warning`). So the two answers are one, here.

    ⚠ Each record the product wrote is a finding, with the code it carries and the line it
    names, because the code is what a repair is looked up by. A document the product accepts
    has none.

    ⚠ A product that cannot be asked is a NOTICE and not a finding, and never silence: a tree
    with no generator built still checks bindings, and a caller told nothing would read "0
    refusals" as the product's agreement. The notice is returned to be shown beside them."""
    try:
        report, refusal = _product_answer(["check", str(document), "--lint"], codegen,
                                          answer="manifest", read=_json_line,
                                          verdicts=("accepted", "refused"))
    except AuthoringError as exc:
        return [], f"the product's own check was not run, so its lints say nothing here: {exc}"
    if report:
        return [], ""
    findings = []
    for record in json.loads(refusal).get("diagnostics") or []:
        code = record.get("code") or "unparsed"
        said = record.get("message") or record.get("unparsed") or ""
        line = (record.get("location") or {}).get("line")
        where = f"document {document.name}" + (f" line {line}" if line else "")
        findings.append(Finding(where, f"{code}: {said}"))
    return findings, ""


def _with_open_matters(report: str) -> str:
    """`report` with `open` (what an accepted run leaves to a person) and,
    when there is something, `next`. Untouched when the run left nothing."""
    answer = json.loads(report)
    matters = open_matters(answer.get("manifest") or {})
    if matters:
        answer["open"] = matters
        answer["next"] = ("accepted is the product's verdict, not the owner's: "
                          "settle each item in `open` before showing this design "
                          "as finished")
    return json.dumps(answer, indent=2, ensure_ascii=False) + "\n"


# The `sce:kind` values the product reads as a statechart
# (`ForgeKind::reads_as_statechart`); a document of any other kind is a forge
# document. Held to the product's own reading of every kind its catalog lists by
# tests/test_a_set_answer_says_what_a_member_leaves_open.py.
KINDS_READ_AS_STATECHART = frozenset({"statechart", "test-component"})


def holds_a_statechart(documents: list[pathlib.Path],
                       cwd: pathlib.Path | None = None) -> bool:
    """Whether the product reads one of `documents` as a statechart, which is
    what `--lint` judges: over a set that holds none the product refuses the
    flag as `cli/usage`, since it would judge nothing.

    Read as the product's `classify_document` reads a document: a root with no
    `sce:kind`, or with a kind the product reads as a statechart, is one, and
    so is a text that is not XML, which the product hands to the statechart
    parse to report. Every other kind is a forge document, an unknown one too.
    A document that cannot be read counts as a statechart: the product refuses
    reading it before any lint is asked. A relative path is read from `cwd`,
    where the product is run.

    ⚠ Not a filing. Each document still goes to the product as `--document`,
    and the product decides which pipeline reads it; this answers only whether
    the lints have a statechart to judge.
    """
    for document in documents:
        path = pathlib.Path(document)
        if cwd is not None and not path.is_absolute():
            path = pathlib.Path(cwd) / path
        try:
            root = ET.parse(path).getroot()
        except (OSError, ET.ParseError):
            return True
        if root.get(f"{SCE_NS}kind", "statechart") in KINDS_READ_AS_STATECHART:
            return True
    return False


def validate_scxml_set(documents: list[pathlib.Path],
                       deploy: pathlib.Path | None = None,
                       codegen: pathlib.Path | None = None, *,
                       profile: pathlib.Path | None = None,
                       cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Check documents that refer to one another, as one set
    (`sce-codegen check --document ...`): a statechart and the event
    schemas it imports, a worker and the link it reads.

    The same JSON object as `validate_scxml`, `open` and `next` included:
    what one member of the set leaves open — a payload the specification
    does not settle, a value chosen without it — is what the set leaves open,
    and a set that came back `accepted` with nothing to say so would be the
    silence `open` exists to end. ⚠ Each document goes in as `--document`, so
    the PRODUCT decides which pipeline reads it; filing them here would be a
    copy of that rule. The manifest describes the set, so it carries no single
    `document_kind`.

    `--lint` whenever the set holds a statechart, as `validate_scxml` asks it
    of one document and for its reason: a caller of this tool is an author.
    The product holds a set's statecharts to the design-time lints only under
    the flag, as it holds one document, and reports every finding of the first
    statechart that has any. ⚠ Until 2026-12-06 its set compile linted every
    statechart whatever the flag said, and this function relied on that and
    asked nothing; from then on an orphan state in a set came back `accepted`.
    Over a set that holds no statechart the product refuses the flag
    (`cli/usage`), since it would judge nothing, so a link and its codec are
    checked without it (`holds_a_statechart`).

    `profile` is the owner's authoring profile, judged against every
    statechart of the set: each departure is a `profile/*` record, all of them
    listed, and the manifest's `profile.judged` says how many documents it was
    applied to — the ones it asks something of, so zero when it asks nothing
    of any document of the set.
    """
    args = ["check"]
    for document in documents:
        args += ["--document", str(document)]
    if holds_a_statechart(documents, cwd):
        args.append("--lint")
    if deploy is not None:
        args += ["--deploy", str(deploy)]
    args += _profile_args(profile)
    report, refusal = _product_answer(args, codegen, answer="manifest",
                                      read=_json_line,
                                      verdicts=("accepted", "refused"), cwd=cwd)
    return (_with_open_matters(report), "") if report else (report, refusal)


def kind_catalog(kind: str | None = None,
                 codegen: pathlib.Path | None = None) -> tuple[str, str]:
    """The product's kind catalog (`sce-codegen kinds`): for each `sce:kind`,
    what a document of it describes, the evidence a specification offers for
    it, what separates it from its neighbours, and a document of it the
    product accepts. `kind` narrows it to one entry.

    ⚠ The catalog is compiled into the generator, so it is asked for rather
    than restated here: an author outside the SCE tree reads the catalog of
    the very binary that will judge the document, and a kind added to the
    product reaches this tool with no edit to it. The name is passed through
    unchecked for `pseudo_page`'s reason -- the product refuses a kind it
    does not have, with the list it does.
    """
    args = ["kinds"]
    if kind is not None:
        args += ["--kind", kind]
    return _product_answer(args, codegen, answer="catalog", read=_json_line)


def _product_answer(args: list[str], codegen: pathlib.Path | None, *,
                    answer: str, read, verdicts: tuple[str, str] = ("done", "refused"),
                    lapsed: str | None = None,
                    cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """One run of the generator under `--error-format=json`, as the JSON
    object every pack-free tool answers with. Returns `(report, refusal)`,
    exactly one non-empty.

    The object is `verdict`, the run's own output under the key `answer`
    (read from stdout by `read`; null on a refusal), and every
    `diagnostics` record stderr carried — the same three fields for every
    tool, so a caller reads one shape. ⚠ One function, so no second tool
    can read a run differently: dropping the records of an accepted run, or
    losing a refusal that carried none.

    `lapsed`, when given, names the verdict for a refusal whose every record
    is `cli/acceptance-lapsed` — an answer about the record, not a failure
    of the run.

    `cwd` is where the run starts: the directory documents handed over as
    text were staged in, so the product names them by the names their
    author gave (`door.scxml`) rather than by a temporary path.
    """
    codegen = pathlib.Path(codegen).resolve() if codegen else _default_codegen()
    if not codegen.exists():
        raise GeneratorUnavailable(
            f"{codegen}: the code generator is not there, so no document can "
            f"be read. Build sce-codegen before using this tool.")
    run = _generator_run([str(codegen), "--error-format", "json", *args], cwd=cwd)
    refused = run.returncode != 0
    diagnostics = _diagnostic_records(run.stderr)
    verdict = verdicts[1] if refused else verdicts[0]
    if (refused and lapsed and diagnostics
            and all(d.get("code") == "cli/acceptance-lapsed" for d in diagnostics)):
        verdict = lapsed
    report = {
        "verdict": verdict,
        answer: None if refused else read(run.stdout),
        "diagnostics": diagnostics,
    }
    if refused and not diagnostics:
        # SCE_ERROR_CONTRACT.md §6: a non-zero exit with no record is the
        # product's defect. Said, not hidden behind an empty list.
        report["diagnostics"] = [{
            "unparsed": run.stderr.strip() or run.stdout.strip(),
            "status": run.returncode,
        }]
    text = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    return ("", text) if refused else (text, "")


def _json_lines(stdout: str) -> list:
    """The records a reporting subcommand printed, one JSON object per line."""
    return [json.loads(line) for line in stdout.splitlines() if line.strip()]


def scenario_set_reading(scenario_set: pathlib.Path,
                         specification: pathlib.Path | None = None,
                         codegen: pathlib.Path | None = None, *,
                         cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """The product's reading of a scenario set (`sce-codegen scenarios`):
    whether it is usable and each problem it found, as `records`.

    With the specification every quote is checked word for word; without it
    none is, and the summary record says so. The command reports problems as
    findings, so a refusal here means the file is not a scenario set at all."""
    args = ["scenarios", str(scenario_set)]
    if specification is not None:
        args += ["--specification", str(specification)]
    return _product_answer(args, codegen, answer="records", read=_json_lines, cwd=cwd)


def scenario_judgement(scenario_set: pathlib.Path, trace: pathlib.Path,
                       codegen: pathlib.Path | None = None) -> tuple[str, str]:
    """The product's judgement of an observation trace against a scenario set
    (`sce-codegen judge-scenarios`), as `records`: the summary, one verdict
    per scenario, then each failed check, gap and problem.

    Nothing is judged here. The verdicts are the product's, one function
    for every driver, so a second driver cannot disagree about them."""
    return _product_answer(["judge-scenarios", str(scenario_set), str(trace)], codegen,
                           answer="records", read=_json_lines)


def _written_paths(stdout: str) -> list:
    """The paths a writing subcommand printed, one per line."""
    return [line for line in stdout.splitlines() if line.strip()]


def diagram_figures(document: pathlib.Path, out: pathlib.Path,
                    page: str | None = None, min_pt: float | None = None,
                    lexicon: str | None = None,
                    manifest: pathlib.Path | None = None,
                    codegen: pathlib.Path | None = None, *,
                    cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Draw the document as print figures (`sce-codegen diagram`): for a
    statechart one SVG per container, for any other kind its own picture
    (a byte layout, a curve, a row of slots, ...) and the table of every
    value it states, written into `out`, and -- given the specification's
    `manifest`, for a statechart -- the requirement checklist pages after
    them. The answer is the list of files.

    ⚠ `page`, `min_pt` and `lexicon` are passed through unchecked and
    omitted when not asked for, for `pseudo_page`'s reason: the product's
    registry is what the names mean, and its defaults are its own. A figure
    too large for the page comes back as the product's refusal
    (`cli/diagram-does-not-fit`, with both sizes) — never a smaller figure.
    """
    args = ["diagram", str(document), "-o", str(out)]
    if page is not None:
        args += ["--page", page]
    if min_pt is not None:
        args += ["--min-pt", repr(float(min_pt))]
    if lexicon is not None:
        args += ["--lexicon", lexicon]
    if manifest is not None:
        args += ["--manifest", str(manifest)]
    return _product_answer(args, codegen, answer="figures", read=_written_paths,
                           cwd=cwd)


def unresolved_markers(document: pathlib.Path,
                       codegen: pathlib.Path | None = None, *,
                       profile: pathlib.Path | None = None,
                       cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Every `sce:unresolved` marker the document carries
    (`sce-codegen unresolved`) — what the author has said is not decided
    yet. An empty list is an answer: nothing is marked.

    With the owner's authoring `profile`, the record of an `sce:assumed` that
    cites one of its house rules says so (`house_rule`). ⚠ The product marks
    it, and this module reads the mark: what a house rule IS belongs to the
    profile, and nothing here reads the file to find out."""
    return _product_answer(["unresolved", str(document), *_profile_args(profile)], codegen,
                           answer="markers", read=_diagnostic_records, cwd=cwd)


def obligation_manifest(document: pathlib.Path, features: list[str] | None = None,
                        codegen: pathlib.Path | None = None, *,
                        cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """What the product derives that the document must be shown to hold
    (`sce-codegen formal obligations`, docs/adr/0169, D5): each obligation by
    its name, its statement, its dischargers, its inputs and its key, and the
    kinds of obligation not derived yet. `features` selects the variant of a
    statechart written against a feature model, an empty list the variant with
    no feature on.

    Asked for, never derived here: the manifest is the command's own line read
    back under `manifest` (docs/adr/0169, order step 16), so what an editor is
    told a document owes is what the judge holds it to, and an obligation the
    generator adds reaches this tool with no edit to it."""
    args = ["formal", "obligations", str(document)]
    if features is not None:
        args.append("--features=" + ",".join(features))
    return _product_answer(args, codegen, answer="manifest", read=_json_line, cwd=cwd)


def review_rows(document: pathlib.Path, statechart: bool,
                codegen: pathlib.Path | None = None, *,
                cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """The product's review table of the document, one record per row:
    `sce-codegen transition-table` for a statechart, `review-table` for any
    other kind. The same object the acceptance report is built from, so two
    documents with equal rows are equal in what the owner accepts.

    Here rather than beside its caller for the reason `pseudo_page` gives:
    this is the one module in the core that runs another program."""
    command = "transition-table" if statechart else "review-table"
    return _product_answer([command, str(document)], codegen,
                           answer="rows", read=_diagnostic_records, cwd=cwd)


def requirement_records(document: pathlib.Path,
                        manifest: pathlib.Path | None = None,
                        codegen: pathlib.Path | None = None, *,
                        cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """The document's requirements (`sce-codegen requirements`): what it
    claims, or — given the specification's manifest — each requirement's
    outcome, `missing` included, which only the manifest can show."""
    args = ["requirements", str(document)]
    if manifest is not None:
        args += ["--manifest", str(manifest)]
    return _product_answer(args, codegen, answer="records", read=_diagnostic_records,
                           cwd=cwd)


def design_requirement_records(documents: list[pathlib.Path],
                               manifest: pathlib.Path,
                               codegen: pathlib.Path | None = None, *,
                               cwd: pathlib.Path | None = None,
                               scenarios: pathlib.Path | None = None,
                               trace: pathlib.Path | None = None) -> tuple[str, str]:
    """Each requirement's outcome for the documents of ONE design, measured
    together (`sce-codegen requirements A B C --manifest`).

    `scenarios` and `trace` (both, or neither) hold the list against examples
    that were played: the PRODUCT judges the set from the trace and moves the
    requirements the examples speak to (`--scenarios --trace`), so what closes
    or fails a requirement is its judgement, passed through.

    ⚠ A design is often a set: a statechart that closes its interface is
    checked with the event schemas it imports, and a schema claims nothing, so
    measured file by file every requirement reads `missing` in each of them. The
    PRODUCT pools the claims — a requirement is met when a node of any document
    claims it — and names each node by its document, so this passes the files
    through and decides nothing. With one document the answer is the product's
    answer for that document, byte for byte.
    """
    args = ["requirements", *(str(document) for document in documents),
            "--manifest", str(manifest)]
    if (scenarios is None) != (trace is None):
        raise ValueError("examples are a scenario set and its trace together, or neither")
    if scenarios is not None:
        args += ["--scenarios", str(scenarios), "--trace", str(trace)]
    return _product_answer(args, codegen, answer="records", read=_diagnostic_records,
                           cwd=cwd)


def acceptance_page(document: pathlib.Path, manifest: pathlib.Path, variant: str,
                    sidecar: pathlib.Path | None = None,
                    codegen: pathlib.Path | None = None, *,
                    cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """The acceptance report a person reads before accepting
    (`sce-codegen acceptance-report`). The page comes back byte for byte,
    for `pseudo_page`'s reason; a refusal as the JSON object."""
    args = ["acceptance-report", str(document), "--manifest", str(manifest),
            "--variant", variant]
    if sidecar is not None:
        args += ["--sidecar", str(sidecar)]
    report, refusal = _product_answer(args, codegen, answer="page",
                                      read=lambda stdout: stdout, cwd=cwd)
    return (json.loads(report)["page"], "") if report else ("", refusal)


def _authored_from(sources, decisions, profile=None, scenarios=None) -> list[str]:
    """`--source` for each specification file, `--decisions` for the decision
    record, `--profile` for the authoring profile and `--scenarios` for the
    scenario set, as `accept` and `acceptance-check` take them."""
    args = []
    for source in sources:
        args += ["--source", str(source)]
    if decisions is not None:
        args += ["--decisions", str(decisions)]
    args += _profile_args(profile)
    if scenarios is not None:
        args += ["--scenarios", str(scenarios)]
    return args


def accept_design(document: pathlib.Path, manifest: pathlib.Path, variant: str,
                  root: pathlib.Path, out: pathlib.Path,
                  codegen: pathlib.Path | None = None, *,
                  sources=(), decisions: pathlib.Path | None = None,
                  profile: pathlib.Path | None = None,
                  scenarios: pathlib.Path | None = None,
                  channel: str | None = None,
                  succeeds: pathlib.Path | None = None,
                  sidecar: pathlib.Path | None = None,
                  cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Pin what a person accepted (`sce-codegen accept`): the record at
    `out` names every file the acceptance rests on, by hash, relative to
    `root`, so `acceptance_holds` can tell when one of them moves.

    `sidecar` is the manifest's sidecar, the sentences behind its ids: only its digest is
    pinned, beside the manifest's. A manifest is coordinates only, so without it two lists of
    one shape and different sentences are one list to a revision's judgment
    (`revision.belongs_to`), and a delta built from another specification belongs to this
    acceptance. The product refuses a sidecar that is not the manifest's own.

    `sources` and `decisions` are what the design was authored from: the
    specification files and the owner's decision record. Pinned too, so a
    revised specification lapses the acceptance, and `acceptance_holds`
    asked about the same files can answer that this design is theirs.

    `profile` is what the design is held to. The product judges the design
    under it first and refuses a statechart that departs from it, so an
    acceptance is never recorded under a profile the design breaks; it is
    pinned beside the others, and the record then answers for this profile
    and no other. The record also keeps the text of each house rule the design
    cited, so a profile that changes afterwards is compared rule by rule.

    `scenarios` is the scenario set whose examples the design is held to:
    pinned by its bytes, so a set edited afterwards lapses the acceptance.

    `channel` is which surface says the owner accepted (`direct` or `relayed`),
    recorded as stated and never verified. ⚠ Passed through unchecked: which words
    exist is the product's to say, and a word it does not know comes back as its
    refusal. Left out, the record says nothing of it.

    `succeeds` is the acceptance record this one replaces. The product reads it
    as a record taken for the same specification and pins it by its bytes beside
    the others; it says how the acceptance stood and cannot lapse it."""
    args = ["accept", str(document), "--manifest", str(manifest),
            "--variant", variant, "--root", str(root), "--out", str(out),
            *_authored_from(sources, decisions, profile, scenarios)]
    if sidecar is not None:
        args += ["--sidecar", str(sidecar)]
    if channel is not None:
        args += ["--channel", channel]
    if succeeds is not None:
        args += ["--succeeds", str(succeeds)]
    # The command prints nothing; what it did is the record at `out`.
    return _product_answer(args, codegen, answer="record",
                           read=lambda _stdout: str(out), cwd=cwd)


def acceptance_holds(record: pathlib.Path, variant: str, root: pathlib.Path,
                     codegen: pathlib.Path | None = None, *,
                     sources=(), decisions: pathlib.Path | None = None,
                     profile: pathlib.Path | None = None,
                     scenarios: pathlib.Path | None = None,
                     cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Whether an acceptance record still holds (`sce-codegen
    acceptance-check`): `holds`, or `lapsed` with the product's record of
    what moved. A lapsed acceptance is an answer, returned as the report.

    With `sources`, `decisions`, `profile` or `scenarios`, holding also means
    the design was authored from exactly those files and held to that profile
    and set of examples, compared by content. A role left out is part of the
    answer: a design accepted under no profile does not answer for a request
    that names one, and the reverse. A profile that moved is said rule by rule
    for the rules the design applied."""
    args = ["acceptance-check", str(record), "--variant", variant,
            "--root", str(root), *_authored_from(sources, decisions, profile, scenarios)]
    report, refusal = _product_answer(args, codegen, answer="record",
                                      read=lambda _stdout: str(record),
                                      verdicts=("holds", "refused"),
                                      lapsed="lapsed", cwd=cwd)
    if refusal and json.loads(refusal)["verdict"] == "lapsed":
        return refusal, ""
    return report, refusal


def acceptance_impact(records: list[pathlib.Path], root: pathlib.Path,
                      codegen: pathlib.Path | None = None, *,
                      cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """Which of several acceptance records still hold, and what moved in the ones
    that do not (`sce-codegen acceptance-impact`), as one JSON object.

    `records` and `by_rule` are the product's lines gathered, not a second
    reading of them: each lapse is the product's own data (`kind`, and for a
    house rule its `id`, `places` and both wordings) beside its sentence, and
    `by_rule` is built from those fields, never from the sentences. A record the
    product could not read is `unusable` in the list and counted in the summary,
    and the scan goes on past it.

    ⚠ The profile is the usual shared file. A record accepted under it lapses
    (`source`) when its bytes move, whichever rule changed; only a design that
    APPLIED the rule that changed also carries a `rule` lapse, which is what
    `by_rule` indexes. A reader asked "who did this edit touch" wants `by_rule`
    first and the plain `lapsed` list second."""
    args = ["acceptance-impact", *(str(record) for record in records), "--root", str(root)]
    report, refusal = _product_answer(args, codegen, answer="lines", read=_json_lines,
                                      cwd=cwd)
    if refusal:
        return "", refusal
    lines = json.loads(report)["lines"]
    summary = next((line for line in lines if line.get("kind") == "acceptance-impact-summary"),
                   None)
    entries = [line for line in lines if line.get("kind") == "acceptance-impact"]
    by_rule: dict[str, list] = {}
    for entry in entries:
        for lapse in entry.get("lapses") or ():
            if lapse.get("kind") == "rule":
                by_rule.setdefault(lapse["id"], []).append({
                    "record": entry["record"], "variant": entry.get("variant"),
                    "places": lapse["places"], "recorded": lapse["recorded"],
                    "current": lapse["current"]})
    answer = {
        "version": 1,
        "summary": {key: summary[key] for key in ("records", "holding", "lapsed", "unusable")}
        if summary else None,
        "records": entries,
        "by_rule": by_rule,
    }
    return json.dumps(answer, indent=2, ensure_ascii=False) + "\n", ""


def acceptance_delta(record: pathlib.Path, root: pathlib.Path,
                     codegen: pathlib.Path | None = None, *,
                     design: pathlib.Path | None = None,
                     cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """What moved in a design since an acceptance record was taken, requirement by
    requirement (`sce-codegen acceptance-delta`), as one JSON object.

    The product compares the record's digests of the rows the owner was shown for
    each requirement with the rows of the design as it is now: `unchanged`,
    `changed` (`moved`, where the rows the record lacks are now, and `gone`, how
    many recorded rows no row matches), `new` (`at`) or `dropped` (`gone`). The
    lines are gathered, not read again. `design` names another draft to compare
    with; left out, the record's own document is compared.

    ⚠ A report, not a verdict: the acceptance lapses by its bytes whatever this
    says, and `unchanged` is the product's closure of what a requirement depends
    on reading the same, not a statement that the requirement is still met."""
    args = ["acceptance-delta", str(record), "--root", str(root)]
    if design is not None:
        args += ["--design", str(design)]
    report, refusal = _product_answer(args, codegen, answer="lines", read=_json_lines,
                                      cwd=cwd)
    if refusal:
        return "", refusal
    answer = delta_object(json.loads(report)["lines"])
    return json.dumps(answer, indent=2, ensure_ascii=False) + "\n", ""


def delta_object(lines: list) -> dict:
    """The lines `acceptance-delta` writes (a line per requirement, the rows that claim nothing,
    a summary) as the one object the authoring tools read, whoever asked the product: the
    generator run here, or the application's command layer asking it of a work.

    Gathered, not read again: what each requirement's evidence did is the product's to say."""
    summary = next((line for line in lines if line.get("kind") == "acceptance-delta-summary"), None)
    unclaimed = next((line for line in lines if line.get("kind") == "acceptance-delta-unclaimed"),
                     None)
    requirements = [{key: value for key, value in line.items() if key not in ("v", "kind")}
                    for line in lines if line.get("kind") == "acceptance-delta"]
    return {
        "version": 1,
        "summary": {key: summary[key] for key in ("requirements", "unchanged", "changed",
                                                  "new", "dropped")} if summary else None,
        "requirements": requirements,
        "unclaimed": {key: unclaimed[key] for key in ("added", "gone")} if unclaimed else None,
    }


def _json_line(stdout: str):
    """The one JSON line a subcommand writes on success -- `check`'s
    manifest, `kinds`' catalog -- or the raw text when it is not one, never
    dropped."""
    line = stdout.strip()
    try:
        return json.loads(line)
    except json.JSONDecodeError:
        return {"unparsed": line}


def _diagnostic_records(stderr: str) -> list:
    """Every NDJSON record on stderr, in the order written.

    A line that is not one is kept as `{"unparsed": ...}`: the contract
    says every stderr line is a record under `--error-format=json`, so a
    line that is not is something the caller should see, not lose.
    """
    records = []
    for line in stderr.splitlines():
        if not line.strip():
            continue
        try:
            records.append(json.loads(line))
        except json.JSONDecodeError:
            records.append({"unparsed": line})
    return records


def pseudo_page(document: pathlib.Path, codegen: pathlib.Path | None,
                deploy: pathlib.Path | None, shape: str | None = None,
                lexicon: str | None = None, *,
                cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """One run of the generator's review surface. Returns `(page, refusal)`.

    ⚠ It lives HERE, in the module that already spawns, rather than beside
    the rest of the rendering seam in `pseudo.py`. Exactly one module in this
    core may run another program -- `test_only_one_module_may_run_another_
    program` holds that -- and the way to add a second caller is to give it a
    function here, not to widen the allowed list. The rule is about how many
    places can reach outside the pack, and composing keeps that at one.

    ⚠ The product's own words come back untouched, the same as `_emit` does
    with a build refusal. A document the surface will not abbreviate is
    refused BY THE PRODUCT, and that refusal names the construct -- which is
    what the author needs to read.

    ⚠ `shape` and `lexicon` are passed through WITHOUT being checked here,
    and nothing in this tool lists what they may be. The product's registry
    is what those names mean; a copy of it here would be a second list that
    goes stale the day a shape is registered, and it would refuse a name the
    product accepts while sounding authoritative about it. An unknown name
    comes back as the product's own refusal, which names the real set.

    ⚠ Omitted rather than defaulted when nobody asked. The generator's own
    defaults are `indent` and `en`, and passing them explicitly would make
    this tool the second place that decides what the default page is.
    """
    codegen = pathlib.Path(codegen).resolve() if codegen else _default_codegen()
    if not codegen.exists():
        raise GeneratorUnavailable(
            f"{codegen}: the code generator is not there, so no document can "
            f"be shown. Build it, or name another with --codegen.")
    argv = [str(codegen), "pseudo", str(document)]
    if deploy is not None:
        argv += ["--deploy", str(deploy)]
    if shape is not None:
        argv += ["--shape", shape]
    if lexicon is not None:
        argv += ["--lexicon", lexicon]
    run = _generator_run(argv, cwd=cwd)
    if run.returncode != 0:
        return "", (run.stderr.strip() or run.stdout.strip()
                    or f"the code generator refused with status "
                       f"{run.returncode}")
    # ⚠ Byte for byte, not stripped. The surface's contract is that a value
    # reaches the page as the author spelled it, and a caller that trims the
    # page is the first thing to break it.
    return run.stdout, ""


def page_provenance(document: pathlib.Path, codegen: pathlib.Path | None = None, *,
                    profile: pathlib.Path | None = None,
                    cwd: pathlib.Path | None = None) -> tuple[str, str]:
    """What a pseudocode page was rendered from, and what the product says of
    that same document. Returns `(lines, refusal)`, exactly one non-empty.

    ⚠ Why it exists. The page and the check were two calls over a path, so a
    document edited between them put a page on the owner's screen that no check
    had seen, and nothing in the answer said which bytes it came from. Here the
    check runs on the document the page was just rendered from, inside the one
    call, and the answer names those bytes by digest. The owner, or whoever
    reviews the answer, compares it with `sha256sum` of the saved file.

    ⚠ It is a line ABOUT the page and never part of it. The `compare` tool's
    `page` level asks whether two drafts render to the same page, and a digest
    inside the page would make every pair differ. The caller sends it as its own
    block after the page.

    ⚠ The check is of this ONE document, and the line says "alone": a statechart
    that imports event-schemas is judged with them by `validate_scxml_set`, and
    a check that cannot find the imports would call a sound set refused. The line
    sends the reader there rather than answering for it.

    ⚠ "Owner acceptance: none recorded" is always said. Nothing on this path
    knows whether a person accepted the design (`scxml_accept` writes that), so
    it says what it knows: an `accepted` here is the product's word, and a page
    that reads as finished is not thereby approved.
    """
    # ⚠ Where the generator finds the document, not where this process is: a
    # document handed as text is named relative to the directory it was staged
    # in, and `cwd` is that directory (`_generator_run(..., cwd=cwd)`).
    path = document if cwd is None or document.is_absolute() else pathlib.Path(cwd) / document
    before = hashlib.sha256(path.read_bytes()).hexdigest()
    report, refusal = validate_scxml(document, codegen, profile=profile, cwd=cwd)
    after = hashlib.sha256(path.read_bytes()).hexdigest()
    if before != after:
        return "", (f"{document.name} changed while it was being checked "
                    f"(sha256 {before[:12]}… then {after[:12]}…), so no page "
                    f"can be said to come from a document that was checked")
    lines = [f"Rendered from the document with sha256 {before}."]
    # ⚠ `_product_answer` returns a REFUSED verdict as the second value, as JSON
    # of the same shape, and an ACCEPTED one as the first. Reading only the
    # first would call a document the product refused "not run".
    answer = json.loads(report or refusal)
    if answer["verdict"] == "refused":
        findings = answer.get("diagnostics") or []
        first = (findings[0].get("code") or findings[0].get("unparsed", "unknown")
                 if findings else "unknown")
        lines.append(f"Product check of that document alone: REFUSED, "
                     f"{len(findings)} finding(s), the first {str(first).splitlines()[0]}. "
                     f"This page shows a document the product does not accept.")
    else:
        lines.append("Product check of that document alone: accepted.")
        lines.extend(f"Left open: {matter}" for matter in answer.get("open", []))
        if not answer.get("open"):
            lines.append("Left open: nothing is marked open, which is not "
                         "the same as nothing being open.")
    lines.append("Owner acceptance: none recorded. The product's check is not "
                 "the owner's acceptance.")
    return "\n".join(lines) + "\n", ""


# ------------------------------------------------------------ the marshalling


def host_memory_of(inputs: dict, conventions) -> list[str]:
    """The inputs whose previous round something OUTSIDE the document keeps.

    ⚠ All three shapes count, because all three are answered from a round
    that has already gone: `previous_of` (another input, last round),
    `state_of` (this document's own output, last round) and a protocol whose
    pack definition carries a `latch` -- a latch answers by which parameter
    moved most recently, which is a fact about the round before.

    ⚠⚠ Counting only the first two would under-report, and under-reporting is
    exactly the defect this figure exists to remove: the run would hold a
    remembered value and the report would not mention it.
    """
    protocols = getattr(conventions, "protocols", None) or {}
    held = []
    for name, rule in inputs.items():
        if rule.get("previous_of") or rule.get("state_of"):
            held.append(name)
        elif rule.get("protocol"):
            if (protocols.get(rule["protocol"]) or {}).get("latch"):
                held.append(name)
    return sorted(held)


def assumed_preconditions_of(conventions) -> dict:
    """The pack's assumed readings, as a verdict carries them."""
    phrases = getattr(conventions, "precondition_phrases", None) or {}
    assumed = getattr(conventions, "precondition_assumed", None) or {}
    return {phrase: {"expression": phrases[phrase], "reason": reason}
            for phrase, reason in sorted(assumed.items())}


def _given(case, address: str):
    return case.given.get(address)


def received_by(model, address: str) -> bool:
    """Whether the component this pack describes receives `address`.

    The interface model is the answer: an address it declares, in any role
    but `output`, is one the component reads. The one place this is asked,
    for the ladder a latch may read and for what a judged case drove.
    """
    entry = model.owning(address)
    return entry is not None and entry.role != "output"


def unreceived_drives(case, model) -> list:
    """What this case drove that the component does not receive.

    ⚠ A record is a test of the PLATFORM, and it may set a value anywhere --
    an upstream component's input whose effect only reaches this one through
    that component, or an address this one simply does not read. Such a drive
    never arrives here, so whatever the case expects may come from a place
    this document cannot see, and judging it blames the document for a
    component it is not. Measured 2026-09-26: cases driving an upstream
    component's inputs were counted as eleven failures of the component that
    reads what the upstream one computes from them, and cases driving a
    namespace the component's own subscriptions do not contain as eight.

    ⚠ An address the component WRITES is not one of these. A record that sets
    it is writing the slot, not sending the document anything, and what that
    leaves there is `Planted`'s to account for -- withholding the case for it
    would refuse the very rounds a test plants a value in to judge.
    """
    if model is None:
        return []

    def own_output(address: str) -> bool:
        entry = model.owning(address)
        return entry is not None and entry.role == "output"

    return sorted(a for a in dict.fromkeys(case.drove or ())
                  if not received_by(model, a) and not own_output(a))


def upstream_effects(case, last_given: dict, model, read_addresses, independent: bool) -> list:
    """The addresses this component reads that the record shows MOVED in this case
    although the case did not drive them: how a drive upstream reaches here.

    A drive this component does not receive is withheld because what the case expects
    may come from somewhere the document cannot see (`unreceived_drives`). That holds
    unless the record also states, as a value of an input the component DOES read,
    what that drive came to. A case whose `given` is the whole input (`independent`)
    and whose read input holds another value than the case before gives the document
    everything the platform's component had, and the drive upstream is only how the
    platform got there. Measured 2026-10-13 over every pack: nine components have such
    cases, 13 of 26 for one and 60 of 855 for another, and no document could be judged
    on them.

    ⚠ Needs a value to compare with: the first time an address is seen is not shown to
    have moved, so a case with nothing before it stays withheld. And a drive that
    changed no read input leaves the case withheld, whatever else `given` states.
    """
    if not independent or not unreceived_drives(case, model):
        return []
    driven = set(case.drove or ())
    return sorted(a for a, value in (case.given or {}).items()
                  if a in read_addresses and a not in driven and a in last_given
                  and not _same(last_given[a], value, _field_at(model, a)))


def unaccounted_drives(case, model, read_addresses, independent: bool) -> list:
    """The drives this component does not receive whose effect the record leaves hidden.

    Without `independent` (the pack says each case's `given` is the WHOLE input) every
    such drive is hidden, as `unreceived_drives` says. With it, a drive upstream is only
    how the platform came to the inputs the record then states, and when the case states
    every address the document reads, the document is handed what the platform's
    component held and nothing is hidden. ⚠ One read address the case does not state
    keeps every such drive hidden: what the case expects may come from the value nobody
    gave.

    Measured 2026-10-13 over every pack: nine components have cases that drive an
    upstream input, all of them with a whole-input `given`; for one component each of
    its 13 judged cases is preceded by a setup step that states the effect, and none
    could be judged.
    """
    outside = unreceived_drives(case, model)
    if not outside or not independent:
        return outside
    given = case.given or {}
    return outside if any(a not in given for a in read_addresses) else []


def withhold_unreceived(result, case, model, outside=None, note: str = "") -> bool:
    """Mark a judged case unjudged when it drove an address this component
    does not receive. True when it did. The round was still computed, so
    what the document keeps moves on exactly as it would have.

    `outside` is the drives that stay hidden (`unaccounted_drives`); left out, every
    drive the component does not receive is. `note` is added to the reason."""
    outside = unreceived_drives(case, model) if outside is None else outside
    if not outside:
        return False
    result.undetermined = sorted(case.expect)
    result.refusal = (
        f"drove {', '.join(outside)}, which this component does not receive "
        f"(the interface model does not declare it as read). The drive never "
        f"reaches this document, so what the case expects may come from "
        f"somewhere it cannot see" + note)
    return True


class Latches:
    """The protocol state carried from one case to the next.

    ⚠ A protocol is not a function of its parameters' CURRENT values. The one
    this was measured against answers by which parameter changed most recently,
    so the same values mean different things depending on what came before --
    which is why it is a protocol and not a comparison. Evaluating it therefore
    needs the cases in the order they happened, and a pack that does not say
    they are ordered gets a refusal instead of a guess.

    Verified against all five cases of one component: two counters, the lamp
    dark until the on-counter first ticks, and dark again on the round the
    off-counter ticks -- including the round where BOTH ticked, which is why
    the tie-break is declared rather than assumed.
    """

    def __init__(self, conventions, model=None):
        self.protocols = getattr(conventions, "protocols", None) or {}
        # What the component RECEIVES, when known: the interface model's
        # inputs. See `receives`.
        self.model = model
        self.previous: dict[str, object] = {}
        self.state: dict[str, bool] = {}
        self._ladder_case = None
        self._ladder_moved: list = []
        self._ladder_reached = None

    def defines(self, protocol: str) -> bool:
        return bool((self.protocols.get(protocol) or {}).get("latch"))

    def receives(self, rungs) -> list:
        """The rungs of a shared ladder this component can observe.

        ⚠ A convention's ladder is the platform's whole ladder, and a
        component is handed only the rungs it reads. A record may still drive
        a rung this component never receives -- it sets up the platform, not
        the component -- and counting it here judged a reading the product
        cannot make: measured 2026-09-25, a component reading two of seven
        rungs was verified against all seven while its host saw two. The
        interface model says which addresses a component reads, so it is what
        decides; with no model to ask, the ladder is taken whole, as before.
        """
        if self.model is None:
            return list(rungs)
        return [rung for rung in rungs if received_by(self.model, rung)]

    @staticmethod
    def _moved(case) -> set:
        """The addresses this round actually MOVED: those it drove, and where the record
        says which of them the platform delivered, only those.

        ⚠ An input written at the value it already held is not delivered, so the component
        is not called for it and nothing moves (`unchanged_drives`, the statechart path,
        already reads it so). A latch read every driven address as moved and so set `ign1On`
        again from a counter the record merely RESTATED: two documents of one component,
        both faithful to "IGN1 on", failed the same case (2026-10-06). The comment this
        replaces argued for restated counters before a record could say `delivered`.
        """
        drove = set(case.drove or ())
        delivered = getattr(case, "delivered", None)
        return drove if delivered is None else drove & set(delivered)

    def _ladder_changes(self, rungs, case, outside=()) -> list:
        """Which rungs of a shared ladder moved this round.

        Watched once per case rather than per input: every input drawing on
        the ladder asks about the same readings, and each keeping its own idea
        of what changed would let one input's evaluation consume the change
        another input needed.

        `outside` are the exclusive states that are not rungs: the supply
        moving to one of them leaves the ladder, and the reading that
        persists below must not outlive it.
        """
        if self._ladder_case is not case:
            self._ladder_case = case
            moved = []
            left = []
            for rung in rungs:
                if case.drove:
                    if rung in self._moved(case):
                        moved.append(rung)
                    continue
                now = case.given.get(rung)
                seen = self.previous.get(f"\x00ladder\x00{rung}", _UNSEEN)
                if seen is not _UNSEEN and now != seen:
                    moved.append(rung)
                self.previous[f"\x00ladder\x00{rung}"] = now
            for state in outside:
                if case.drove:
                    if state in self._moved(case):
                        left.append(state)
                    continue
                now = case.given.get(state)
                seen = self.previous.get(f"\x00ladder\x00{state}", _UNSEEN)
                if seen is not _UNSEEN and now != seen:
                    left.append(state)
                self.previous[f"\x00ladder\x00{state}"] = now
            # ⚠ A rung the record does not mention this round leaves the
            # ladder where it was; the reading persists until another rung is
            # asserted. So an empty list means "unchanged", never "off".
            if moved:
                self._ladder_reached = max(moved, key=rungs.index)
            # ⚠ ... or until the supply moves to a state that is not on the
            # ladder at all. Of a rung and such a state moved in one round the
            # one the record listed last is where the supply is; with no order
            # recorded the rung stands, as it always did. Without this the
            # persisted rung outlived `ElapsedOff700ms` and read the supply as
            # on again on the next round that moved neither (2026-10-07).
            if left:
                order = list(case.drove or ())
                last_rung = max((order.index(r) for r in moved if r in order), default=-1)
                last_left = max((order.index(s) for s in left if s in order), default=-1)
                if not moved or last_left > last_rung:
                    self._ladder_reached = None
            self._ladder_moved = ([self._ladder_reached]
                                  if self._ladder_reached else [])
        return self._ladder_moved

    def _taken_by(self, key: str, latch: dict, parameters: dict, rungs, case) -> list:
        """The other states of one exclusive reading that moved this round.

        ⚠ A pack's `exclusive` lists EVERY state of a reading that is in exactly one state at a
        time: the one that moved last is the state, and moving another takes the state away
        from whatever held it. A latch over two parameters cannot say that. Measured
        2026-10-07 on a supply whose counters are `ElapsedOn0ms` .. `ElapsedOn10s`,
        `ElapsedOff0ms` and `ElapsedOff700ms`: the input "IGN1 on" cleared only on `ElapsedOff0ms`
        and the input "IGN1 off after 700 ms" only on `ElapsedOn0ms`, so a round that moved only
        `ElapsedOff700ms` left the first true and one that moved only `ElapsedOff0ms` left the
        second true, where the platform holds one state and both are false. Five cases of one
        component, each judged right by the host.

        ⚠ An input on the cumulative ladder is taken only by a state OUTSIDE the ladder: how the
        rungs include one another is the ladder's own order (`lowered`), and counting them here
        too would make a round that moved two rungs clear the higher one. An input whose own
        counter is not on the ladder is taken by every other state."""
        states = self.receives(latch.get("exclusive") or [])
        if not states:
            return []
        mine = parameters.get(latch["set_when_changed"])
        if mine in rungs:
            taking = [s for s in states if s not in (latch.get("cumulative") or [])]
        else:
            taking = [s for s in states if s != mine]
        moved = []
        for address in taking:
            if case.drove:
                if address in self._moved(case):
                    moved.append(address)
                continue
            now = case.given.get(address)
            seen = self.previous.get(f"{key}\x00exclusive\x00{address}", _UNSEEN)
            if seen is not _UNSEEN and now != seen:
                moved.append(address)
            self.previous[f"{key}\x00exclusive\x00{address}"] = now
        return moved

    def value(self, key: str, protocol: str, parameters: dict, case) -> bool:
        latch = self.protocols[protocol]["latch"]
        held = self.state.get(key, latch.get("initial", "clear") == "set")
        changed = set()
        for param, address in parameters.items():
            if case.drove:
                # ⚠ The record says what it set. Preferred over a subtraction
                # because a counter RESTATED at the same reading is still a
                # statement that the thing happened again -- and subtracting
                # reads that as nothing happening. On one corpus a ladder
                # stood at identical readings for dozens of consecutive cases
                # while the record went on asserting them.
                if address in self._moved(case):
                    changed.add(param)
                continue
            now = case.given.get(address)
            seen = self.previous.get(f"{key}\x00{param}", _UNSEEN)
            if seen is not _UNSEEN and now != seen:
                changed.add(param)
            self.previous[f"{key}\x00{param}"] = now
        sets = latch["set_when_changed"] in changed
        # ⚠ WHICH address did the setting, kept because the tie-break needs it
        # and it is not always this input's own counter: a cumulative ladder
        # can set this input from a rung it never names. Assuming it was the
        # input's own address raised on four components.
        set_by = parameters.get(latch["set_when_changed"]) if sets else None
        # ⚠ Reaching a later rung INCLUDES every earlier one. Without this an
        # input asking "has it been on at all" goes false the moment a longer
        # reading passes -- which is precisely the state that input exists to
        # describe. The ladder is watched globally rather than per input,
        # because a rung this input does not name is still a rung it includes.
        rungs = self.receives(latch.get("cumulative") or [])
        # ⚠ Read the ladder on EVERY round, not only on the rounds where this
        # input has not already been set. Where the ladder stands is a global
        # observation, not this input's conclusion, and skipping it whenever
        # the latch happens to set leaves the reading stale: measured
        # 2026-09-22, an input was still told the ladder sat at the bottom
        # rung several rounds after the record had stepped it up, because
        # every round that moved it up had also set the latch and so never
        # looked. The guard below used to wrap this call, which is what made
        # the reading depend on the asker.
        outside = [s for s in self.receives(latch.get("exclusive") or [])
                   if s not in (latch.get("cumulative") or [])]
        reached = self._ladder_changes(rungs, case, outside) if rungs else []
        # ⚠ A rung BELOW this input's own is the ladder being asserted again
        # from lower down, and that is not silence -- it is a statement that
        # the longer reading has stopped holding. Without this the latch only
        # ever rose: an input asking "has the longer reading passed" stayed
        # true after the record put the ladder back at the bottom, because
        # nothing that round named its own counter and a held latch looked
        # like the honest answer. Measured 2026-09-22 on an output whose
        # record steps the ladder down between cases: it stayed on for a round
        # the record calls off, and the DOCUMENT was blamed for it.
        # ⚠⚠ The oracle this pack was derived from reads the ladder the same
        # way -- `rung(last asserted) >= rung(wanted) > 0`, recomputed every
        # round rather than latched upward. Only the upward half was carried
        # over, and the half that was dropped is the one that says "no".
        lowered = False
        if rungs and not sets:
            mine = parameters.get(latch["set_when_changed"])
            if mine in rungs:
                for rung in reached:
                    if rungs.index(rung) >= rungs.index(mine):
                        sets, set_by = True, rung
                        break
                    lowered = True
        taken = self._taken_by(key, latch, parameters, rungs, case)
        clears = latch["clear_when_changed"] in changed or lowered or bool(taken)
        if sets and clears:
            both = latch.get("both", "clear")
            order = list(case.drove)
            cleared_by = parameters.get(latch["clear_when_changed"])
            # Of everything that cleared it this round, the one the record listed last.
            clearers = ([cleared_by] if latch["clear_when_changed"] in changed else []) + taken
            listed = [a for a in clearers if a in order]
            if listed:
                cleared_by = max(listed, key=order.index)
            if both == "last" and set_by in order and cleared_by in order:
                # Whichever the record listed later is the more recent, which
                # is what this idiom is named for. No arbitrary winner.
                held = order.index(set_by) > order.index(cleared_by)
            else:
                # Either the pack asked for a fixed winner, or the record did
                # not place both -- in which case there is no "later" to read
                # and a declared default is the honest answer.
                held = both == "set"
        elif sets:
            held = True
        elif clears:
            held = False
        self.state[key] = held
        return held


_UNSEEN = object()
# An output whose value depended on an unresolved input on the round it was
# remembered. A later round that reads it back cannot be judged either.
_UNDETERMINED = object()
# How many unresolved inputs a run will enumerate. Each doubles every case.
MAX_OPEN_INPUTS = 6
# A `hold_last` output with nothing held yet: the slot is not written.
_NOT_WRITTEN = object()


def _held(name: str, rule: dict, value, history) -> object:
    """The value a `hold_last` rule writes this round.

    ⚠ Carried over from the oracle the first packs were measured with, which
    kept it in the binding on purpose: "the event slot says WHAT is turning
    off, so its identifier keeps its last value when every condition is false
    -- that is the slot's structure, not the specification's, so the binding
    holds it". The first authoring core never took it over; three components
    written against the oracle then had every case unjudged, because the
    document's "no event" value had no entry in the map.
    """
    why = landing.form_refusal(rule)
    if why:
        raise VerifyError(f"output {name!r}: {why}")
    if landing.mapped(rule["map"], value)[0]:
        return value
    return history.held.get(name, _NOT_WRITTEN)


class Planted:
    """Values a record wrote straight into positions this binding writes.

    A product's own test may set an output slot itself -- an event's
    identifier, before the round that is to turn that event off -- and the
    slot then holds what the TEST wrote until the component writes it again.
    A component that writes nothing there this round leaves that value for
    the test to read, and the test expects it.

    ⚠ This verifier did not know the test had written there. Measured
    2026-09-27 over thirteen components: five had records that drive an
    output position directly, 1,009 times between them; one document had
    seven of its cases judged against a value the record never left there
    (the identifier the document wrote rounds earlier, where the record had
    since planted another) and more refused as "written by this binding and
    nothing was written this round", when the product reads the planted
    value in both.

    ⚠ Only positions the binding writes. A position no rule claims is not
    this document's to answer, planted or not, and stays `unchecked`.

    ⚠ It lives for ONE case -- its setup rounds and the round judged. Across
    cases the order is a promise the examples may not have made, and a value
    carried from another case is exactly the kind of answer from nowhere the
    `unwritten` refusal exists to stop.

    ⚠ A planted value is the record's, not the document's: a case whose every
    compared position held only planted values has judged nothing the
    document computed, and `CaseJudge.judge` says so.
    """

    def __init__(self, bound: set):
        self.bound = bound
        self.values: dict = {}
        self.owner = None

    def plant(self, step, owner) -> None:
        """What this step's record wrote into this binding's positions."""
        if owner is not self.owner:
            self.owner, self.values = owner, {}
        given = step.given or {}
        for address in step.drove or ():
            if address in self.bound and address in given:
                self.values[address] = given[address]

    def overwritten(self, positions) -> None:
        """The document wrote these this round: the slot holds its value now."""
        for address in positions:
            self.values.pop(address, None)

    def surviving(self, positions) -> dict:
        """What would still stand if the document wrote `positions` now --
        read without committing, for a reading taken at a moment that may
        not be the one judged (`StatechartRun.moments`)."""
        return {a: v for a, v in self.values.items() if a not in positions}

    def stand_in(self, produced: dict, undetermined=frozenset()) -> set:
        """Fill in what the slot holds where this round wrote nothing.

        Called after `overwritten`, so every value left is newer than the
        document's last write there -- including one a `hold_last` rule would
        otherwise replay from before the record planted over it.
        """
        for address, value in self.values.items():
            if address not in undetermined:
                produced[address] = value
        return set(self.values) - set(undetermined)


class History:
    """What the round before produced, for the rules that ask about it.

    A specification writes transitions -- "when it becomes X" -- and a
    transition is not a fact about now. So the binding can say `previous_of`
    (what another input read last round) and `state_of` (what this document
    produced last round), and both need the cases in the order they happened.

    ⚠ The FIRST round has no round before it, and the two are not alike there:

      previous_of   may fall back to the input's current value, which is the
                    assumption that nothing had changed before observation
                    began. That is what edge detection means in practice, and
                    it is stated rather than hidden.
      state_of      has nothing to fall back on. An output fed back before it
                    has ever been produced is a number nobody computed, so
                    without a declared `initial` the first round is a refusal.
    """

    def __init__(self):
        self.inputs: dict[str, object] = {}
        self.outputs: dict[str, object] = {}
        # Output name -> the last value a `hold_last` rule WROTE. A slot the
        # component does not write keeps what it held; this is that slot.
        self.held: dict[str, object] = {}
        # Position -> what the round before it left there, for every position a round wrote:
        # what an event slot held before a round moved it, which is what a component that
        # `announces_old_off` publishes off first. A slot keeps what it held, so a round that
        # does not write a position leaves the older value here.
        self.published: dict[str, object] = {}
        self.started = False

    def earlier(self, name, rule, case, latches, model):
        if rule.get("previous_of"):
            target = rule["previous_of"]
            if self.started and target in self.inputs:
                return self.inputs[target]
            if "initial" in rule:
                return rule["initial"]
            return _UNSEEN          # the caller resolves this to "as it is now"
        target = rule["state_of"]
        if self.started and target in self.outputs:
            return self.outputs[target]
        if "initial" in rule:
            return rule["initial"]
        raise VerifyError(
            f"input {name!r}: feeds back the output {target!r} before the "
            f"document has ever produced it, and the binding declares no "
            f"`initial`. The first round would read a number nobody computed.")


#: The symbol an event record's `Stat` has while the event is not shown.
_EVENT_OFF = "OFF"


def first_announcement(model, history: History | None, produced: dict,
                       undetermined=frozenset(), planted=None) -> dict:
    """What a round's FIRST announcement says, for a case read as `observed: first`.

    `planted` is what the record wrote into the slots before this round (`Planted.values`,
    taken before the round's own writes): the slot holds THAT, not what the document last
    wrote there. ⚠ A record that sets an event's identifier by itself and then moves the
    input leaves the host's cache at the identifier the test chose: set to the identifier the
    round ends on, nothing moves and the first announcement is the new event on. Measured
    2026-10-14: the document's own earlier identifier was read instead, and a document that
    behaved as the component does failed three cases of one component.

    A document computes where a slot stands AFTER a round; the host announces the round's
    writes in order. For a component that `announces_old_off`, a round that moves an event
    slot from one event to another announces the OLD event off before it announces the new
    one -- so what a case reading the first announcement sees is `(old ID, OFF)`, not the
    state the round ends in. The rule is the one the connecting code writes
    (`GETCACHEDVALUE`, then `flushLastGroup`): only while the old event was shown, and only
    when the identifier changes.

    Returns the positions whose first announcement differs from the state the round ended
    in, with the value each one announces; `{}` when nothing moved, or when the slot, or
    what it held before, is not settled.
    """
    if history is None or not history.started:
        return {}
    announced: dict = {}
    for entry in model.by_address.values():
        if not entry.announces_old_off:
            continue
        identity, status = f"{entry.address}.ID", f"{entry.address}.Stat"
        now = produced.get(identity)
        before = (planted or {}).get(identity, history.published.get(identity))
        shown = history.published.get(status)
        stat_field = entry.field("Stat")
        if (identity in undetermined or status in undetermined
                or not isinstance(now, str) or not isinstance(before, str)
                or not now or not before or now == before
                or shown is None or shown == _EVENT_OFF
                or stat_field is None or not stat_field.admits(_EVENT_OFF)):
            continue
        announced[identity], announced[status] = before, _EVENT_OFF
    return announced


def rule_addresses(rule: dict, latches: Latches | None) -> set:
    """The addresses whose movement tells a statechart's input rule to send its event: the
    rule's own address, or for a `protocol` every address the protocol draws on -- its
    parameters and the ladder and exclusive states it includes, as far as the component
    receives them."""
    if not rule.get("protocol"):
        address = rule.get("address")
        return {address} if address else set()
    addresses = set((rule.get("parameters") or {}).values())
    spec = ((latches.protocols.get(rule["protocol"]) or {}).get("latch") or {}) if latches else {}
    for key in ("cumulative", "exclusive"):
        addresses.update(latches.receives(spec.get(key) or []) if latches else ())
    return addresses


def input_value(name: str, rule: dict, case, latches: Latches | None = None,
                model=None, history: History | None = None, conv=None,
                sce_type: str | None = None, variants: dict | None = None):
    """One of the document's inputs, from what the case drove.

    Every branch here is a key the binding schema publishes. A rule using a
    key this cannot evaluate raises rather than defaulting: an input silently
    read as False is a document that was run on inputs nobody supplied, and
    the verdict would be about that run rather than about the document.

    `sce_type` is what the document declares this input to be, and `variants`
    the enumeration it names, if it names one. A rule naming an address and
    nothing else is read as that type -- see `delivery`.
    """
    if rule.get("internal"):
        raise VerifyError(f"input {name!r}: 'internal' is an output key")
    if "variant_is" in rule:
        # ⚠ Read off the CASE. A record tagged with a build and never setting
        # any configuration signal is ordinary -- the tag IS the statement --
        # and a case that does not carry one answers false rather than
        # refusing, because "this record is not from that build" is a true
        # answer and an untagged record is from no particular build.
        return case.variant in set(rule["variant_is"])
    if rule.get("clock"):
        # ⚠ Time is read off the CASE, not off an address. A record that did
        # not say when it was taken cannot drive a document that watches the
        # clock, and reading zero instead would make every duration answer as
        # though no time had passed -- true of no round that ever happened.
        if case.elapsed_ms is None and case.elapsed_window is not None:
            # A window is not an absence: the record DID say, only as bounds.
            # A clock input needs the number, and either end of the window
            # would be a time no run is known to have read.
            lo, hi = case.elapsed_window
            raise VerifyError(
                f"input {name!r} is the clock and this case knows its time only "
                f"between {lo:g} and {hi:g} ms, so there is no one reading to "
                f"hand the document")
        if case.elapsed_ms is None:
            # Records often note the time only on the cases where it mattered.
            # What the others mean is the binding's to say, for the same
            # reason a missing number is: there is no safe silent answer.
            if "when_absent" in rule:
                return rule["when_absent"]
            raise VerifyError(
                f"input {name!r} is the clock and this case records no "
                f"`elapsed_ms`. Say what an unrecorded time reads as with "
                f"`when_absent`.")
        return case.elapsed_ms
    if rule.get("protocol"):
        protocol = rule["protocol"]
        if latches is None:
            raise VerifyError(
                f"input {name!r}: reads {protocol!r}, whose answer depends on "
                f"which parameter changed most recently, and the examples do "
                f"not declare themselves `ordered`. Without an order there is "
                f"no previous round to have changed from.")
        if not latches.defines(protocol):
            raise VerifyError(
                f"input {name!r}: the pack names the protocol {protocol!r} and "
                f"never defines it, so this verifier has nothing to evaluate. "
                f"Give it a `latch` in the conventions, or verify a document "
                f"that does not use it.")
        parameters = rule.get("parameters") or {}
        missing = [p for p in latches.protocols[protocol]["parameters"]
                   if p not in parameters]
        if missing:
            raise VerifyError(f"input {name!r}: {protocol!r} needs parameter(s) "
                              f"{', '.join(missing)}")
        return latches.value(name, protocol, parameters, case)
    # ⚠ Both of these need the round before, so both need an ORDER. Reading a
    # set of cases in file order would be reading a promise nobody made.
    if rule.get("previous_of") or rule.get("state_of"):
        if history is None:
            which = "previous_of" if rule.get("previous_of") else "state_of"
            raise VerifyError(
                f"input {name!r}: reads {which}, which needs the round before "
                f"it, and the examples do not declare themselves `ordered`.")
        return history.earlier(name, rule, case, latches, model)
    address = rule.get("address")
    if not address:
        raise VerifyError(f"input {name!r}: the binding gives it no address")
    value = _given(case, address)
    if rule.get("absent"):
        # ⚠ Absence is not always a missing key. A record commonly writes a
        # TOKEN in the value's place -- the conventions already declare which,
        # and the schema for them already says "a binding expresses them with
        # `absent: true`". The core simply never read the list, so a source
        # the record explicitly marked as not reporting counted as present and
        # twelve telltales stayed dark across four components.
        if address not in case.given:
            return True
        tokens = {str(t).strip().lower()
                  for t in (getattr(conv, "absence_tokens", None) or ())}
        return str(value).strip().lower() in tokens
    # ⚠ The comparison goes through the value space, on this side too. A case
    # records `1` where the binding names `ON`, because a record and a
    # specification are kept by different people. Comparing the spellings
    # instead made every symbol comparison false, every input arrive as False,
    # and the document answer OFF everywhere -- which reads as a broken
    # document rather than as a verifier that never resolved the symbol.
    field_ = _field_at(model, address) if model is not None else None
    if "equals" in rule:
        return _same(value, rule["equals"], field_)
    if "equals_any" in rule:
        return any(_same(value, v, field_) for v in rule["equals_any"])
    if "not_equals" in rule:
        return not _same(value, rule["not_equals"], field_)
    # ⚠ Nothing left but the address itself, so it hands the document its own
    # value, read as the document's declared type. This used to raise "the
    # binding says nothing about how to read" unless the rule restated the
    # type as `number: true` -- and a text input had no key at all.
    try:
        return delivery.read_as_is(
            name, rule, value, address in case.given, sce_type, field_,
            getattr(conv, "absence_tokens", None) or (), variants)
    except delivery.DeliveryError as exc:
        raise VerifyError(str(exc)) from exc


def output_values(name: str, rule: dict, computed) -> dict:
    """Where one of the document's outputs lands, as address.field -> value."""
    if rule.get("internal"):
        return {}
    address = rule.get("address")
    if not address:
        raise VerifyError(f"output {name!r}: the binding gives it no address")
    # The judgement `check` makes of this rule before any case runs.
    why = landing.form_refusal(rule)
    if why:
        raise VerifyError(f"output {name!r}: {why}")
    out = {}
    key = address + (f".{rule['field']}" if rule.get("field") else "")
    if "map" in rule:
        # ⚠ A document output declared `bool` arrives as True/False, and a map
        # of a two-valued field is written 0/1, true/false, or as YAML's own
        # booleans. Those are the same two cases, and comparing spellings made
        # a boolean output unmappable -- reported as "the binding's map has no
        # entry", which sends a reader to edit a binding that was right. One
        # reading for every site, `landing.names_value`.
        found, written = landing.mapped(rule["map"], computed)
        if not found:
            raise VerifyError(
                f"output {name!r}: the document produced {computed!r} and the "
                f"binding's map has no entry for it")
        out[key] = written
    else:
        out[key] = computed
    # `when` first and `also` after, which is the order the schema states: a
    # default in `also` fills what `when` left alone rather than replacing it.
    for value, fields in (rule.get("when") or {}).items():
        if landing.names_value(value, computed):
            for fname, fvalue in fields.items():
                out[f"{address}.{fname}"] = fvalue
    for fname, fvalue in (rule.get("also") or {}).items():
        out.setdefault(f"{address}.{fname}", fvalue)
    return out


def written_positions(outputs: dict) -> tuple[set, dict]:
    """Every position the binding writes, and which output writes it.

    ⚠ Counted the way `output_values` WRITES, fields `also` and `when` carry
    included. Both run paths used to count only `address.field`, so a binding
    that wrote an event's ID beside its status was reported as never writing
    the ID -- "the examples read N address(es) the binding never writes" --
    while the very same run produced and judged it. A report that contradicts
    the run beside it is read as the run being wrong. And the count lived in
    two copies, so the two paths could not even disagree consistently.
    """
    bound: set = set()
    writes: dict = {}
    for name, rule in outputs.items():
        if rule.get("unresolved") or rule.get("internal") or not rule.get("address"):
            continue
        address = rule["address"]
        keys = [address + (f".{rule['field']}" if rule.get("field") else "")]
        for fields in (rule.get("when") or {}).values():
            keys += [f"{address}.{fname}" for fname in fields]
        keys += [f"{address}.{fname}" for fname in (rule.get("also") or {})]
        for key in keys:
            bound.add(key)
            writes.setdefault(key, name)
    return bound, writes


def _field_at(model, key: str):
    """The model's field for an `address` or `address.field` key.

    The lookup is the model's (`Model.field_at`), so `check` asks the same
    question with the same answer.
    """
    return model.field_at(key)


def _same(want, got, field_=None) -> bool:
    """Equal as the position means it, not as Python spells it.

    ⚠ Two spellings of one value is the normal case, not an edge. A record kept
    by one team writes `2` where another writes `ON`, and both are that field's
    value. The MODEL is the authority on which symbol a code is, so the
    comparison goes through the value space rather than through `str`.
    Without this, a document computing every answer correctly failed every
    case, and the report blamed the document.
    """
    if want == got:
        return True
    if str(want).strip() == str(got).strip():
        return True
    # ⚠ A number written two ways is one number. A record keeps `0.0` where a
    # document computes `0`, and comparing the SPELLINGS called six cases
    # failures across three components -- the document had the value right and
    # the report blamed it, which is the same defect as comparing a symbol
    # against its own code.
    try:
        left, right = float(str(want).strip()), float(str(got).strip())
        if left == right:
            return True
        # ⚠ A real is equal to the platform's own comparison, which is not bit for bit. The
        # product's validator accepts the double one place away (`9999 * 0.1` is
        # 999.9000000000001, the record says 999.9; the original component computes that very
        # double and passes its own test), and rejects a real that went through binary32
        # (a relative error of 1.5e-8). Measured 2026-10-06 in three components, where an exact
        # comparison failed cases the product passes. 1e-12 is far above a place in the 17th
        # digit and far below a binary32 rounding.
        if math.isfinite(left) and math.isfinite(right) and \
                math.isclose(left, right, rel_tol=1e-12, abs_tol=0.0):
            return True
    except (TypeError, ValueError):
        pass
    values = getattr(field_, "values", None)
    if not values:
        return False

    def symbol(value):
        text = str(value).strip()
        if text in values:
            return text
        for name, code in values.items():
            if str(code) == text:
                return name
        return None

    left, right = symbol(want), symbol(got)
    return left is not None and left == right


# ------------------------------------------------------------------ the whole


# --------------------------------------------------------- driving a machine


# A statechart is not READ, it is DRIVEN: events go in, and what it produces
# for anything outside leaves as a `<send>` (W3C SCXML 6.2). Nothing about the
# calling convention above survives that, which is why this is its own path
# rather than a branch inside the one below. Which kinds those are is
# `check.STATECHART_KINDS`, because `check` judges their bindings by the same
# rule (`check.driving_refusals`).


def positions_written_now(rule: dict, value) -> set:
    """The positions one output's rule writes this round, whatever it writes.

    `output_values` answers WHAT lands and refuses a value its map lacks; this
    answers only WHERE, for rounds nobody judges (`Planted.overwritten`), and
    so must not refuse: a setup round is never failed on its values.
    A `hold_last` rule whose value has no entry in its map writes nothing --
    the slot keeps what it held, which is the rule's whole meaning.
    """
    if rule.get("internal") or not rule.get("address"):
        return set()
    if "map" in rule and not landing.mapped(rule["map"], value)[0]:
        if rule.get("hold_last"):
            return set()
    address = rule["address"]
    out = {address + (f".{rule['field']}" if rule.get("field") else "")}
    out.update(f"{address}.{f}" for v, fields in (rule.get("when") or {}).items()
               if landing.names_value(v, value) for f in fields)
    out.update(f"{address}.{f}" for f in (rule.get("also") or {}))
    return out


def sent_value(name: str, rule: dict, requests):
    """What one case's sends say this output became."""
    sent = rule.get("sent") or {}
    wanted = sent.get("processor")
    matching = [r for r in requests
                if wanted is None or r.processor_type == wanted]
    if not matching:
        # ⚠ Not an absence to skip over. A machine that should have signalled
        # and did not is the failure most worth catching, and an output that
        # simply fails to appear is reported as a position nobody looked at.
        return rule["when_nothing_sent"]
    # ⚠ The LAST. A machine crossing two states in one case sends twice, and
    # what the position HOLDS when the case ends is what `expect` describes.
    # The first would be a moment inside the case that no record claimed.
    request = matching[-1]
    if sent.get("param"):
        values = request.params.get(sent["param"]) or []
        if len(values) != 1:
            raise VerifyError(
                f"output {name!r}: reads the param {sent['param']!r}, which "
                f"this send carried {len(values)} time(s). `<param>` may "
                f"repeat under one name, and choosing among them would be the "
                f"driver deciding something the document said more than once")
        return values[0]
    if sent.get("content"):
        return request.content
    return request.event_name


def open_frame(pack: Pack, inputs: dict, outputs: dict,
               backend: str = "") -> tuple[Verification, set, dict]:
    """What either path reports before a case runs, from the binding alone.

    One copy for both paths. The statechart path was written by copying this
    block from the computation path, and a field added to one later would
    have been missing from the other with nothing to say so.
    """
    bound, writes = written_positions(outputs)
    verification = Verification(backend=backend)
    expected = {a for case in pack.examples.cases for a in case.expect}
    verification.unbound = sorted(expected - bound)
    verification.unasserted = sorted(bound - expected)
    verification.host_memory = host_memory_of(inputs, pack.conventions)
    verification.assumed_preconditions = assumed_preconditions_of(pack.conventions)
    verification.unresolved = {n: r["unresolved"] for n, r in sorted(inputs.items())
                               if r.get("unresolved")}
    verification.unaddressed_outputs = {
        n: r["unresolved"] for n, r in sorted(outputs.items())
        if r.get("unresolved") and not r.get("internal")}
    return verification, bound, writes


def _suffixes_written(rule: dict) -> set:
    """The tail of every position an output rule writes, address left off.

    `written_positions` builds each position as the address followed by
    these, so an output with no address yet can only have written a position
    that ends in one of them. An empty tail is a rule writing the bare
    address, which any position could be.
    """
    tails = {f".{rule['field']}" if rule.get("field") else ""}
    for fields in (rule.get("when") or {}).values():
        tails |= {f".{fname}" for fname in fields}
    tails |= {f".{fname}" for fname in (rule.get("also") or {})}
    return tails


class CaseJudge:
    """What a case's expectations say about what a run produced.

    ⚠ ONE copy, for both paths. Each had its own, and the rule that a case
    with a withheld position is not a pass lived in only one of them.
    """

    def __init__(self, verification: Verification, pack: Pack, binding: dict,
                 declared, outputs: dict, bound: set, writes: dict):
        self.verification, self.model = verification, pack.model
        self.binding, self.declared = binding, declared
        self.bound, self.writes = bound, writes
        # ⚠ An output with no address yet still writes SOMEWHERE -- a place
        # nobody has named. Every position the examples read that no named
        # rule writes may be that place. These used to be counted `unchecked`,
        # as positions no rule of this binding claims, and an unchecked
        # position does not stop a pass: measured 2026-09-22, a binding that
        # failed one case of five passed all five, exit 0, once the failing
        # output was written `unresolved`. That is the loophole the input
        # side had already closed -- write `unresolved` wherever it is hard
        # and watch the pass count hold.
        self.unaddressed = {name: _suffixes_written(outputs[name])
                            for name in verification.unaddressed_outputs}
        verification.assumptions = recorded_assumptions(declared, binding)
        for position, writer in sorted(writes.items()):
            for key in self._guesses_behind(writer):
                if key in verification.assumptions:
                    verification.assumptions[key].positions.append(position)

    def rebuild_refuted(self) -> None:
        """`verification.refuted` again, from the failures the results hold now.

        It is filled as each case is judged, so a verdict that was replaced afterwards (a case the
        plays of one document did not agree on, `_agreed_across_the_clock`) would leave the guess
        it failed at marked as refuted. The same lookup `_judge` makes, over what stands."""
        refuted = self.verification.refuted
        refuted.clear()
        for result in self.verification.results:
            for address, _, _ in result.failures:
                rests_on = assumption_behind(self.writes.get(address), self.declared, self.binding)
                if rests_on:
                    refuted.setdefault(address, rests_on)

    def attribute(self) -> None:
        """Credit or blame every recorded guess by the JUDGED cases.

        Run once the cases are done, over `results` rather than inside
        `judge`: a setup round is judged too, and nothing is claimed on it,
        so neither is anything credited to a guess by it.

        ⚠ A case that was refused credits nothing -- its positions were not
        an answer -- but a failure it recorded before refusing still blames:
        a wrong value that WAS settled is wrong however the rest came out.
        """
        known = self.verification.assumptions
        for result in self.verification.results:
            failed = {address: (want, got) for address, want, got in result.failures}
            for address in result.compared:
                keys = [k for k in self._guesses_behind(self.writes.get(address))
                        if k in known]
                for key in keys:
                    if address in failed:
                        want, got = failed[address]
                        others = [known[k].marker or known[k].subject
                                  for k in keys if k != key]
                        if others:
                            known[key].implicated_by.append(
                                (result.name, address, want, got, others))
                        else:
                            known[key].refuted_by.append(
                                (result.name, address, want, got))
                    elif result.judged and result.name not in known[key].held_in:
                        known[key].held_in.append(result.name)

    def _guesses_behind(self, writer) -> list:
        """`assumption_keys_behind`, for a judge that may have no document
        (one built to ask a single question of its positions)."""
        if self.declared is None:
            return []
        return assumption_keys_behind(writer, self.declared, self.binding)

    def landing_here(self, position: str) -> list:
        """The unaddressed outputs this position could turn out to be."""
        if position in self.bound:
            return []
        return [name for name, tails in self.unaddressed.items()
                if "" in tails or any(position.endswith(t) for t in tails if t)]

    def judge(self, result: CaseResult, case, produced: dict,
              undetermined=frozenset(), open_values=(), planted=frozenset(),
              released=()) -> None:
        """`_judge`, and for a case whose drive upstream was released (`unaccounted_drives`)
        only a pass stands.

        ⚠ The record's `given` is what the platform's component held, but a drive upstream
        may have changed a read input after it was written: one record states a speed of
        0 beside a drive whose result, two components away, is 106. A document that
        agrees is agreeing with more than it was given, and that stands. One that does
        not may be wrong or may be right about what the record hides, and the two cannot
        be told apart, so it is withheld as before -- never failed for it. Measured
        2026-10-13: releasing every such case failed a document on exactly that value.
        """
        if not released:
            return self._judge(result, case, produced, undetermined, open_values, planted)
        refuted = dict(self.verification.refuted)
        self._judge(result, case, produced, undetermined, open_values, planted)
        if result.failures:
            self.verification.refuted.clear()
            self.verification.refuted.update(refuted)
            result.failures, result.compared = [], []
            result.unchecked, result.unwritten, result.undetermined = [], [], []
            withhold_unreceived(result, case, self.model, list(released),
                                "; the record states every input the document reads, but the "
                                "document and the case disagree, and what the drive changed "
                                "upstream is not in the record")

    def _judge(self, result: CaseResult, case, produced: dict,
               undetermined=frozenset(), open_values=(), planted=frozenset()) -> None:
        """Compare every position the case expects, and close the verdict.

        `undetermined` is what the run itself could not settle; `open_values`
        names what it rested on, for the refusal. `planted` are positions
        whose value in `produced` is one the record itself wrote there
        (`Planted`): compared, because the product reads them, and not
        counted as anything the document computed.
        """
        resting_on: set = set()
        compared = 0
        held_planted = []
        for address, want in sorted(case.expect.items()):
            maybe = self.landing_here(address)
            if address in undetermined or maybe:
                result.undetermined.append(address)
                resting_on.update(maybe if maybe else open_values)
                continue
            if address not in produced:
                # ⚠ Two different silences. A position no rule claims is this
                # binding having nothing to say there; a position a rule claims
                # and did not write this round is the document's own output,
                # unread. Both used to land in `unchecked`, which does not stop
                # a pass -- so a case expecting a value at a slot nothing had
                # written yet passed on the other positions.
                (result.unwritten if address in self.bound
                 else result.unchecked).append(address)
                continue
            if address in planted:
                held_planted.append(address)
            else:
                compared += 1
                result.compared.append(address)
            if not _same(want, produced[address], _field_at(self.model, address)):
                result.failures.append((address, want, produced[address]))
                rests_on = assumption_behind(self.writes.get(address),
                                             self.declared, self.binding)
                if rests_on:
                    self.verification.refuted.setdefault(address, rests_on)
        # ⚠ A case with ANY withheld position is not a pass. The first version
        # only refused one whose EVERY position was withheld, and it never
        # fired: a case that expects an event also expects the identifier and
        # sound the binding writes as constants, those come out identical
        # under any input, and so a case whose whole point -- on or off --
        # depended on the unknown still counted as passed on the constants
        # alone. Measured on the first probe: 4 passed, when 3 of the 4 had
        # their status withheld. A wrong answer on a position that WAS settled
        # is still a failure: withholding the unknown does not excuse what was
        # known.
        #
        # The same holds for a position the document itself writes and did not
        # write this round: what the record read there is whatever the slot
        # held, which is not an answer of this round's.
        if result.failures:
            return
        why = []
        if result.undetermined:
            why.append(
                f"{len(result.undetermined)} position(s) this case expects "
                f"depend on unresolved value(s) {', '.join(sorted(resting_on))}")
        if result.unwritten:
            why.append(
                f"{', '.join(result.unwritten)}: written by this binding, and "
                f"nothing was written there this round (a `hold_last` slot "
                f"with nothing held yet, or a `when` field for another value), "
                f"so what the record read is not an answer of this run's")
        if why:
            result.refusal = ("; ".join(why) + "; the rest agreed, but a case "
                              "is not passed on part of what it asserts")
            return
        # ⚠ A case that compared NOTHING is not a pass either. A position no
        # rule of this binding claims stays `unchecked` rather than refusing
        # the case, because another document may write it -- that is
        # `coverage`'s question. But when that is true of EVERY position a
        # case expects, the case has judged nothing, and counting it passed
        # is a verdict about nothing. Measured 2026-09-25: a binding with
        # input rules and no output rule at all came back "8 passed, 0 failed"
        # over eight cases none of which read a single value it computed.
        if case.expect and not compared and result.unchecked:
            result.refusal = (
                f"no rule of this binding writes any of the "
                f"{len(result.unchecked)} position(s) this case expects "
                f"({', '.join(result.unchecked)}), so nothing was compared")
        elif case.expect and not compared and held_planted:
            result.refusal = (
                f"every position this case expects that agreed "
                f"({', '.join(held_planted)}) held a value the record itself "
                f"wrote there, and the document wrote none of them this round, "
                f"so nothing the document computed was compared")


def unchanged_drives(step, last: dict, model) -> set:
    """The addresses this step drove at the value they already held.

    A record's `drove` says the platform WROTE an address; it does not say
    the write changed anything. Whether an unchanged write reaches the
    document is the host's delivery rule, `activation` -- the binding's or
    the pack's `host` (`activation_in_force`). The first value an address is
    seen at is a change.

    ⚠ Where the record says which drives the platform DELIVERED, that is the
    answer and nothing is compared: the platform may decide on what it
    carries before the value space names it, where two readings are one
    symbol here (the examples schema's `delivered`).
    """
    if step.delivered is not None:
        return set(step.drove or ()) - set(step.delivered)
    return {address for address in (step.drove or ())
            if address in last and address in step.given
            and _same(last[address], step.given[address], _field_at(model, address))}


def remember_given(step, last: dict) -> None:
    """What the platform holds after this step, as the record states it."""
    last.update(step.given or {})


def restatement_needs_activation(cases, model, activation) -> str:
    """Why these records cannot be replayed through a statechart, if they cannot.

    ⚠ Replaying a restated write as an event is a guess about the platform,
    and the wrong guess passes a document the product fails: measured
    2026-09-23, a setup step rewrote two inputs at the values they held, the
    replay sent both events and revived a machine an earlier event had reset,
    and the product -- which runs the component only when an input changes --
    sent nothing and failed the case the replay passed.
    """
    if activation == "on-change":
        return ""
    last: dict = {}
    for step, owner, judged in rounds_of(cases):
        same = unchanged_drives(step, last, model)
        remember_given(step, last)
        if same:
            where = owner.name + ("" if judged else " (setup)")
            return (f"case {where!r} drives {', '.join(sorted(same))} at the "
                    f"value it already held. Whether that reaches the document "
                    f"is the host's delivery rule, and the binding does not say "
                    f"it: `activation: on-change` means an unchanged input "
                    f"reaches nothing"
                    + ("" if activation is None else
                       f" (`{activation}` cannot be replayed from records of "
                       f"changes)"))
    return ""


def rounds_of(cases):
    """Every round the examples drive, in order, and whether it is judged.

    A case's `before` steps come first and are driven like any round -- the
    machine, the latches and the remembered values all move -- but nothing is
    judged on them. They are the setup the record states, not a claim about
    the result.
    """
    for case in cases:
        for step in case.before:
            yield step, case, False
        yield case, case, True


def deliveries(addresses, model, host: dict) -> list[list]:
    """The rounds one recorded step is cut into: the addresses each delivers, in order.

    Under `host.rounds: per-delivery` the platform hands a step's inputs to the component one
    delivery at a time, in the order the record drove them, and every address the model names
    with the same `delivered_with` arrives in the same one -- the delivery takes the place of
    its first address; an address the model gives no name is a delivery of its own. Otherwise
    the step is one round, as it always was.

    ⚠ One round per step was the only reading, and it is wrong where a step drives addresses of
    two deliveries: the first round lands what it sent before the second runs. Measured
    2026-10-14 against a platform's acceptance validator: the second of two such rounds sent
    nothing to an output the first had turned on, the case read it off, and the one-round
    reading -- the last send of the whole step -- passed what the platform failed.
    """
    addresses = list(addresses)
    if host.get("rounds") != "per-delivery":
        return [addresses] if addresses else []
    by_address = getattr(model, "by_address", {}) if model is not None else {}
    grouped: dict = {}
    for address in addresses:
        entry = by_address.get(address)
        name = entry.delivered_with if entry is not None and entry.delivered_with else None
        grouped.setdefault(("delivery", name) if name else ("address", address), []).append(address)
    return list(grouped.values())


def _kept(delivered, addresses):
    """A step's `delivered`, narrowed to `addresses`; None where the record does not say."""
    return None if delivered is None else tuple(a for a in delivered if a in addresses)


def split_step(step, prior: dict, model, host: dict, read: set) -> list:
    """`step` as the rounds the host runs it in.

    Under `host.rounds: per-delivery` a step that changes addresses the document reads in more
    than one delivery (`deliveries`) is one step per delivery, in the order driven. Each drives
    its own delivery and holds what the platform holds once that delivery has run: the record's
    values for what has been delivered so far, the step before's for what is still to come. The
    last is the step itself with only its last delivery driven, so a judged step keeps its name,
    what it expects and when it was read. One delivery, or no rounds stated: `[step]`.

    ⚠ A drive the document does not read -- a slot the record planted, an address the
    component does not receive -- is no delivery of this document's: it stays with the last
    part, where the rules about it (planting, withholding what the component cannot see) read
    it as they always did. An address restating its value delivers nothing (`unchanged_drives`)
    and stays there too.
    """
    if host.get("rounds") != "per-delivery":
        return [step]
    unchanged = unchanged_drives(step, prior, model)
    drove = list(dict.fromkeys(step.drove or ()))
    split = [a for a in drove if a in read and a not in unchanged]
    parts = deliveries(split, model, host)
    if len(parts) <= 1:
        return [step]
    others = tuple(a for a in drove if a not in split)
    out = []
    for number, part in enumerate(parts, start=1):
        later = {a for p in parts[number:] for a in p}
        if not later:
            driven = (*part, *others)
            out.append(dataclasses.replace(step, drove=driven,
                                           delivered=_kept(step.delivered, driven)))
            break
        held = {a: v for a, v in (step.given or {}).items() if a not in later}
        held.update({a: prior[a] for a in later if a in prior})
        out.append(dataclasses.replace(
            step, name=f"{step.name} (delivery {number} of {len(parts)})", given=held,
            drove=tuple(part), delivered=_kept(step.delivered, part), expect={},
            elapsed_ms=None, elapsed_window=_between_deliveries(step), before=()))
    return out


#: How long the platform takes between two deliveries of one step: it hands each over as soon as
#: the one before has been taken (the validator's subscription wait is 50 ms).
DELIVERY_GAP_MS = 50.0


def _between_deliveries(step):
    """The age at which a delivery that another of the same step follows was handed over.

    The platform hands a step's deliveries over one after another, so a delivery that is not
    the last is followed by the next at once: it happened within `DELIVERY_GAP_MS` of the
    step's drive, or within the step's own upper bound when that is shorter. A step that
    records no time gives these none either, and the machine, if it waits on a delayed act,
    is not dated.

    ⚠ This was `None`, which `StatechartRun.observe` refuses while a delayed act is pending:
    the first delivery of a step arms a wait and the second delivery of the same step
    reached a machine nobody would date. Measured 2026-10-15: one component's setup step
    drives the signal that starts a 10 s wait and, in the same step, two elapsed-time
    signals; its case was withheld for a reading no record could name.

    ⚠ And the step's own upper bound is when the STEP was read, not when its early
    deliveries were handed over: taking it as theirs (a first version of this did) gave a
    delivery of a step read at 60 s the slack of 60 s, past a 60 s wait it had armed, and
    fifteen cases of another component went from judged to "no configuration from here on
    is known".
    """
    window = step.elapsed_window
    return None if window is None else (0.0, min(float(window[1]), DELIVERY_GAP_MS))


def host_rounds(examples, model, host: dict, read: set, sources: bool = False):
    """`rounds_of`, every step cut into the rounds the host runs it in (`split_step`).

    Yields `(step, case, judged, part)` -- `part` counting from 0 within the recorded step,
    judged only on the last part of a judged step -- and, with `sources`, the step as recorded
    after it. The state the parts are cut against is what the steps before held, reset at
    each case's first step where the examples do not declare an order (`last_given` is reset
    there for the same reason).
    """
    prior: dict = {}
    for step, owner, judged in rounds_of(examples.cases):
        if not examples.ordered and step is (owner.before[0] if owner.before else owner):
            prior.clear()
        parts = split_step(step, prior, model, host, read)
        remember_given(step, prior)
        for part, piece in enumerate(parts):
            out = (piece, owner, judged and part == len(parts) - 1, part)
            yield out + ((step,) if sources else ())


class StatechartRun:
    """One engine, driven through the cases in the order they happened.

    ⚠ The engine is NOT rebuilt per case. An examples file is ONE run: what a
    case observes is partly the result of the cases before it, which is the
    whole reason the document has states. Restarting between cases would
    verify a machine that forgets, and that is a different document.
    """

    def __init__(self, module, build: Build, model=None, payloads=None,
                 absence_tokens=(), absent_addresses=frozenset(), trace: bool = False,
                 plan: tuple = ()):
        # How each deadline that falls inside a window is taken, in the order they come: True when
        # the act fired before the window closed, False when it had not (`settle`). One more than
        # the plan holds is a `ClockFork`, and the caller plays the run again with it.
        self.plan = tuple(plan)
        self.forks = 0
        # The addresses some rule reads the SILENCE of (`absent: true`): while one is not
        # reporting, only those rules fire for it.
        self.absent_addresses = frozenset(absent_addresses)
        # The interface model, so `becomes` is compared as the position means
        # it rather than as the record happens to spell it.
        self.model = model
        self.build = build
        self.module = module
        # Event name -> {field -> `sce:type`}: what a `carries` rule fills, as
        # the document declares it (`Document.payloads`).
        self.payloads = payloads or {}
        self.absence_tokens = absence_tokens
        self.readers = _host_names(module, "readers")
        # The sink lives where the machine does: the sends are made in the
        # process that plays the design and come back as copies (`sandbox`).
        self.recorder = module.new_recorder()
        try:
            self.engine = module.create_engine()
            for processor in build.declared:
                self.engine.register_event_processor(processor, self.recorder)
            self.engine.initialize()
        except sandbox.WorkerStopped:
            raise
        except Exception as exc:  # noqa: BLE001 - a machine that cannot start is the answer
            # The engine's own words, as a refusal of the run: a design whose child
            # session cannot be started (`No module named 'child_sm'`) used to leave
            # `verify` with a traceback and the owner with no answer.
            raise VerifyError(f"the engine could not start the design: "
                              f"{type(exc).__name__}: {exc}") from exc
        # A machine that is cut short or fails on its way into the initial
        # configuration is not the design's, and no case read off it can be.
        self.check(" while the machine was starting")
        # Whatever the machine did on its way into the initial configuration
        # belongs to no case, because no record drove it.
        self.recorder.take()
        # What the machine DOES, for `--explain` only (`Engine.set_observer`): attached after the
        # start, which no case drove, and only when asked, so a run nobody asked to explain
        # carries no tap and cannot differ from one that never could.
        self.trace = None
        if trace:
            self.trace = module.new_trace_recorder()
            self.engine.set_observer(self.trace)
        # How far real time may be ahead of the engine's clock, from the
        # windows records gave instead of numbers (`observe`).
        self.slack_ms = 0.0
        # Every event this run handed the machine since the last `take_delivered`: `(name, data)`.
        # Kept for `--explain` alone, which shows what a case was driven with; nothing is judged on it.
        self.delivered: list = []

    def take_delivered(self) -> list:
        """The events handed to the machine since the last call, and reset. One case, one reading."""
        taken, self.delivered = self.delivered, []
        return taken

    def take_trace(self) -> list:
        """What the machine did since the last call, and reset; empty when no one asked."""
        return self.trace.take() if self.trace is not None else []

    def active_states(self, declared) -> dict:
        """Every state the document names that is active now, to SHOW and never to judge.

        ⚠ Through `is_state_active`, the predicate W3C SCXML 5.9.2 gives the document as `In()`,
        and for display only: a state is not an output (`declared_value`), so asserting on one
        would break on a rename that changed nothing about what the document does. A state the
        engine cannot be asked about is shown as unreadable, not left out, because a missing line
        reads as inactive and the case was asked to be explained."""
        active = {}
        for state in declared.states:
            try:
                if self.engine.policy.is_state_active(state, self.engine):
                    active[state] = True
            except Exception as exc:  # noqa: BLE001 - shown, and it must not change a verdict
                active[state] = f"unreadable: {type(exc).__name__}"
        return active

    def check(self, when: str = "") -> None:
        """Say so, if the run has stopped being the design's behaviour.

        ⚠ Asked after the machine starts and after every step taken (an event
        sent, time moved), through the one rule every consumer of a run shares
        (`lowering.stopped_run`). Measured 2026-10-02 against `da8e53c9ea` by an
        outside review: a design whose macrostep the engine cut passed the case a
        design that settles passes, because the reading after it said nothing
        was wrong. Raised as `RunStopped`, which withholds this case and every
        later one, since they share the run."""
        stopped = self.module.procedure("check", engine=self.engine)
        if stopped is not None:
            raise RunStopped(f"the engine {stopped}{when}, so from here on the machine is "
                             f"not the design's behaviour")

    def event(self, name: str):
        found = self.engine.policy.get_event_from_name(name)
        if found is None:
            raise VerifyError(
                f"the document declares no event named {name!r}. Sending it "
                f"would leave the machine where it was, and every reading "
                f"afterwards would be of a machine nobody drove")
        return found

    def _absent_in(self, address, case) -> bool:
        """Whether the case leaves the address not reporting: no value, or a token the
        conventions list as absence (a signal timeout)."""
        if address not in case.given:
            return True
        value = case.given.get(address)
        tokens = {str(t).strip().lower() for t in self.absence_tokens}
        return value is None or str(value).strip().lower() in tokens

    def drive(self, rule: dict, case) -> bool:
        """Send this input's event if the case drove it. True when sent."""
        address = rule.get("address")
        if address is None or address not in (case.drove or ()):
            return False
        absent = self._absent_in(address, case)
        if rule.get("absent"):
            # The platform tells the component a signal fell silent; the event is the news,
            # and there is no value to hand over.
            if not absent:
                return False
            self.engine.send_event(self.event(rule["event"]))
            self.delivered.append((rule["event"], None))
            self.check()
            return True
        if absent and address in self.absent_addresses:
            # A silent address is not a value: where the binding reads its silence, the rules
            # that read a value are not told of it.
            return False
        becomes = rule.get("becomes")
        # ⚠ Through the value space, as `equals` already is on the computation
        # side. A record writes `1` where the binding names `LOCK`; comparing
        # the spellings sent no event for any case of a document whose inputs
        # are enumerations, and every case came back "could not be judged".
        field_ = _field_at(self.model, address) if self.model is not None else None
        if becomes is not None and not _same(case.given.get(address), becomes, field_):
            return False
        if rule.get("carries"):
            self.send_carrying(rule, case, field_)
        else:
            self.engine.send_event(self.event(rule["event"]))
            self.delivered.append((rule["event"], None))
        self.check()
        return True

    def drive_protocol(self, name: str, rule: dict, case, latches) -> bool:
        """Send a `protocol` rule's event with the protocol's truth value as the event's data.

        The value is what a computation reading the same protocol would be handed
        (`input_value`), so a statechart and a transform read one ladder one way. True when sent.

        ⚠ Only a CHANGE of that value is news, as for any carried value: a protocol's addresses
        move more often than its reading does (a longer rung is reached while the supply stays
        on), and a machine told "on" again reads a new edge, which restarts whatever it counts
        from one. The first reading is always told.
        """
        value = bool(input_value(name, rule, case, latches, self.model))
        told = self.__dict__.setdefault("protocol_told", {})
        if told.get(name) is value:
            # The component was called for an address the binding reads and the reading did not
            # move: a round took place and the machine was told nothing.
            return True
        told[name] = value
        event, field_ = rule["event"], rule["carries"]
        self.event(event)
        why = self.module.procedure("send_with_data", engine=self.engine,
                                    event=event, data=json.dumps({field_: value}))
        if why:
            raise VerifyError(why)
        self.delivered.append((event, {field_: value}))
        self.check()
        return True

    def send_carrying(self, rule: dict, case, field_) -> None:
        """Send the rule's event with the address's value as the event's data.

        ⚠ The value is read as the TYPE THE EVENT-SCHEMA DECLARES for the field,
        by the reading a computation's input gets (`delivery.read_as_is`), so a
        record that writes `0x21` or `33` hands the machine the number 33 and a
        value the field cannot hold is refused by name and not truncated. A whole
        number into an integer field is sent as an integer: the reading returns
        every number as a float, and the runtime refuses a float for an `int32`
        (`event_payload._as`), which would drop the event and leave the guard
        reading the value the machine started with.
        """
        event, name = rule["event"], rule["carries"]
        self.event(event)  # the refusal for an event the document does not declare
        sce_type = self.payloads.get(event, {}).get(name)
        address = rule["address"]
        reading = {k: v for k, v in rule.items() if k not in ("event", "carries", "becomes")}
        try:
            value = delivery.read_as_is(
                address, reading, case.given.get(address), address in case.given,
                sce_type, field_, self.absence_tokens)
        except delivery.DeliveryError as exc:
            raise VerifyError(str(exc)) from exc
        if (delivery.document_class(sce_type) == "number"
                and sce_type.startswith(("int", "uint"))):
            if value != int(value):
                raise VerifyError(
                    f"{address} is {value!r}, and the event-schema declares "
                    f"{name!r} `{sce_type}`, which holds a whole number only")
            value = int(value)
        why = self.module.procedure("send_with_data", engine=self.engine,
                                    event=event, data=json.dumps({name: value}))
        if why:
            raise VerifyError(why)
        self.delivered.append((event, {name: value}))

    def acting_on(self, event_name: str, declared) -> str | None:
        """An active state that could act on this event now, if any.

        ⚠ The one place the active configuration is asked, and it is asked
        only to WITHHOLD. `declared_value` explains why a state is never
        asserted on; nothing here asserts on one either. A state named here
        makes no case pass or fail -- it stops a verdict from being claimed
        about a run whose next move nobody can say. Renaming a state changes
        which name this returns and nothing about what is judged.

        ⚠⚠ Through `is_state_active`, the predicate W3C SCXML 5.9.2 gives the
        document itself as `In()`, rather than a walk of the engine's
        configuration. A state with no id cannot be asked about, so it is
        taken to be active: the question is whether the event COULD matter,
        and not knowing is a yes.
        """
        for state in declared.states_acting_on(event_name):
            if state is None:
                return "(a state with no id)"
            if self.engine.policy.is_state_active(state, self.engine):
                return state
        return None

    def declared_value(self, name: str):
        """What one of the document's own declared outputs is holding now.

        ⚠ This is NOT reaching into the machine. `sce:direction="out"` is the
        document declaring that variable part of its outward surface -- the
        generator emits a host-facing accessor for every one of them, and
        `check` refuses a binding that leaves one uncovered. Renaming it is an
        interface change, and a verification that breaks on one is right to.
        The active CONFIGURATION is the opposite case and stays unreadable: no
        state is declared an output anywhere, so asserting on one would break
        on a rename that changed nothing about what the document does.

        ⚠⚠ Through the ACCESSOR, never the session. Reaching past it into the
        engine's private session id would be this package helping itself to
        the runtime's insides to read a value the runtime already offers.
        """
        method = self.readers.get(name)
        reader = getattr(self.engine.policy, method, None) if method else None
        if reader is None:
            refused = self.build.unreadable(name)
            if refused is not None:
                where = (f" in {refused['language']}" if refused.get("language")
                         else "")
                raise VerifyError(
                    f"output {name!r}: the document declares it an output and "
                    f"the generator gave it no reader -- "
                    f"{refused.get('reason', 'no reason recorded')}{where}. "
                    f"A reader exists in every backend or in none, so rename "
                    f"the variable")
            raise VerifyError(
                f"output {name!r}: the document declares it an output and the "
                f"generated machine offers no accessor for it. One is emitted "
                f"for a variable whose type the document settles, so this "
                f"one's type is not settled")
        value = reader()
        if value is None:
            raise VerifyError(
                f"output {name!r}: the machine cannot say what it is holding. "
                f"That answer covers a session that never initialised, a "
                f"variable assigned a value of another type, and an engine "
                f"that refused -- and none of them is a value to judge a case "
                f"on")
        return value

    def advance(self, ms: float) -> None:
        """Move the machine's clock forward by `ms`, from one deadline to the next.

        ⚠ Never in one jump. The engine pops the due entries one macrostep apart,
        so a long step does not step over a deadline the document distinguishes;
        but it dates a timer from the END of the move that fires it, so a machine
        that arms its next timer when one fires was read where the jump left it
        and not where real time put it. Measured 2026-10-02 against
        `ea810d48fb`: a signal that flashes 400 ms after a train, by two timers
        of 200, read DARK at a record's 600 ms and failed a correct case, while
        the same behaviour as one timer passed. The step is the engine's own next
        deadline (`time_until_next_scheduled_ms`) -- not a size chosen here, which
        its runtime warns against, because the host owns this clock outright. A
        scenario and a comparison move time through the same function
        (`lowering.advance`), and the walk is one exchange with the worker."""
        stopped = self.module.procedure("advance", engine=self.engine, ms=int(ms),
                                        max_time_stops=MAX_TIME_STOPS)
        if stopped is not None:
            raise VerifyError(f"the record {stopped}, so what the machine holds after it "
                              f"cannot be read")
        self.check()

    def waiting_on_a_delayed_act(self) -> bool:
        """Whether a delayed act is pending: the machine will do something when time passes."""
        return self.engine.time_until_next_scheduled_ms() is not None

    def observe(self, case) -> None:
        """Move virtual time to the moment this case was observed.

        ⚠ NOTHING IS SUBTRACTED FROM ANYTHING. `elapsed_ms` is the age of
        the SITUATION, and the situation is what this case just drove, so
        the observation sits exactly that far after the drive. Reading it
        as a delta between two cases would be wrong twice over: the field
        restarts whenever the situation does, and its own schema says a
        record where it goes backwards is ordinary rather than broken.
        """
        if case.elapsed_window is None:
            if self.engine.time_until_next_scheduled_ms() is not None:
                raise VerifyError(
                    "the machine is waiting on a delayed act and this case "
                    "records no `elapsed_ms`, so nothing says whether the "
                    "wait was over when it was observed. Reading it here "
                    "would date the reading to a moment no record names")
            return
        lo, hi = case.elapsed_window
        if lo < 0:
            raise VerifyError(
                f"records `elapsed_ms` of {lo:g}, and an age "
                f"cannot be negative. A LATER case reading lower than an "
                f"earlier one is ordinary -- the situation restarted -- but "
                f"a single one below zero says the record means something "
                f"else by the field")
        # ⚠ A WINDOW MOVES THE CLOCK TO ITS EARLIEST END and widens what is
        # not known. The engine can stand at one instant only; the record
        # stood somewhere in [lo, hi]. So the engine goes to lo, and `slack`
        # grows by hi - lo: real time may now be ahead of the engine by up
        # to that much, carried over every step until nothing is pending.
        # A deadline the engine has not reached but which lies within the
        # slack may or may not have fired in the run the record describes --
        # and from that moment no configuration is known, so the run is
        # given up rather than judged on one of two machines.
        self.slack_ms += hi - lo
        self.advance(lo)
        self.settle(fork=True)

    def settle(self, fork: bool = False) -> None:
        """After a step: forget the slack if nothing is pending, and where a pending deadline lies
        within it, either give the run up or take it as the plan says.

        `fork` is for a step nothing was read at afterwards (`observe`): the run then goes on from
        the choice. A reading taken before the deadline cannot be followed by one made after, because
        what the act sent in between would belong to no case, so those give the run up as before.

        A deadline inside the slack is one of two things in the run the record describes: the act
        had fired by the time the step ended (`True`: the engine is moved to it, and the slack is
        what is left after it), or it had not (`False`: real time was ahead of the engine by less
        than the act's distance, at the millisecond the clock counts in)."""
        for _ in range(MAX_TIME_STOPS):
            due = self.engine.time_until_next_scheduled_ms()
            if due is None:
                # Nothing pending: the uncertainty had nothing left to move.
                self.slack_ms = 0.0
                return
            if due > self.slack_ms:
                return
            message = (f"a delayed act is due {due} ms after the earliest moment "
                       f"this record can have reached, and the record may have run "
                       f"up to {self.slack_ms:g} ms past it -- whether it fired is "
                       f"not known, so no configuration from here on is")
            if not fork:
                raise ClockLost(message)
            if self.forks >= len(self.plan):
                raise ClockFork(message, self.forks)
            fired = self.plan[self.forks]
            self.forks += 1
            if not fired:
                self.slack_ms = due - 1
                return
            self.advance(due)
            self.slack_ms -= due
        raise ClockLost(f"the machine's deadlines inside a time the record gives as a window "
                        f"did not end within {MAX_TIME_STOPS} of them, so no configuration from "
                        f"here on is known")

    def moments(self, case, from_drive: bool = False):
        """The instants a JUDGED step's reading may be taken at, earliest
        first, each yielded as its age after the drive in ms.

        ⚠ A judged reading is not "the state at the window's end". A harness
        that waits UP TO a timeout returns at the first notification that
        satisfies it -- so the record says the expectation held at SOME moment
        in the window, and the verdict is about the first one. Measured
        2026-09-27: a case asserting that an event arrives 2 s after the drive
        (within 1990..2020 ms) could only be withheld while its window was
        read as one unknown instant -- the deadline it asserts falls inside
        the window by design. So the engine visits the window's earliest end
        and then each deadline inside it; the caller reads the machine at each
        and stops at the first that meets the case, else at the window's end.

        The slack a setup step left still holds: a deadline beyond the window
        but within the slack may or may not have been inside it, and is not
        guessed at (`ClockLost`). The slack is unchanged by the reading -- the
        harness returned when the machine answered, not at a moment of its
        own choosing.

        `from_drive` starts at the drive's own round instead of the window's
        earliest end: a reading taken at the FIRST announcement must see the
        rounds before the window as well, since an announcement there is the
        one the harness returned at, too early.
        """
        lo, hi = case.elapsed_window or (0, 0)
        if lo < 0:
            raise VerifyError(f"records `elapsed_ms` of {lo:g}, and an age cannot be negative")
        start = 0 if from_drive else lo
        span = hi - start
        self.advance(start)
        yield start
        elapsed = 0
        while True:
            due = self.engine.time_until_next_scheduled_ms()
            if due is None or elapsed + due > span + self.slack_ms:
                break
            if elapsed + due > span:
                beyond = elapsed + due - span
                message = (f"a delayed act is due {beyond:g} ms after "
                           f"the window this case was read in closes, and earlier "
                           f"steps may have run up to {self.slack_ms:g} ms past the "
                           f"engine's clock -- whether it fell inside is not known")
                # Either the act fell inside the window (real time was that far ahead of the
                # engine's clock: the reading takes it) or it had not (the window closed first).
                if self.forks >= len(self.plan):
                    raise ClockFork(message, self.forks)
                fired = self.plan[self.forks]
                self.forks += 1
                if not fired:
                    self.slack_ms = beyond - 1
                    break
                self.slack_ms -= beyond
            self.advance(due)
            elapsed += due
            yield start + elapsed
        if elapsed < span:
            # Nothing answered inside: the harness read at the window's end.
            self.advance(span - elapsed)
            yield hi


def _send_line(request) -> str:
    """One `<send>` the machine made, as a line: the processor, the event and what it carried."""
    params = {name: (values[0] if len(values) == 1 else list(values))
              for name, values in (getattr(request, "params", None) or {}).items()}
    line = f"{request.processor_type} {request.event_name}"
    if params:
        line += f" {params}"
    content = getattr(request, "content", "")
    return f"{line} content={content!r}" if content else line


def _shown_statechart(run, declared, trace: list, read) -> dict:
    """What `--explain` shows of a case a statechart was DRIVEN through.

    The same three parts as for a computation (`CaseResult.shown`), in a statechart's terms: the
    events the binding handed the machine, in order; every `<send>` it made, each with the age after
    the drive the machine was READ at when the send was taken, and the positions the binding landed
    from them; and the states that are active afterwards.

    ⚠ The age is the point. A failure says a position was written at 0 ms where 10 s was expected,
    and cannot say which send, in which round, from which state wrote it -- those are the values
    between the drive and the position. It is the instant of the reading and not of the send: a
    case read at one instant takes every send made on the way there, so a send made at 500 ms and
    read at 600 ms shows 600. A case read as its first announcement visits each deadline, and
    there the two agree. The datamodel's variables are not shown: the generator
    gives a reader only to what the document declares an output, and reaching past it into the
    engine would be this package helping itself to the runtime's insides (`declared_value`)."""
    inputs = {f"{n:02d} event": name if data is None else f"{name} {data}"
              for n, (name, data) in enumerate(run.take_delivered(), 1)}
    returned: dict = {}
    count = 0
    for moment, sends in trace:
        for request in sends:
            count += 1
            returned[f"send {count:02d} read at {moment:g} ms"] = _send_line(request)
    returned.update({f"wrote {address}": value for address, value in sorted(read.produced.items())})
    return {"inputs": inputs, "happened": _happened(run.take_trace()), "returned": returned,
            "kept": {f"active {state}": how for state, how in run.active_states(declared).items()}}


def _happened(steps: list) -> dict:
    """What the machine did, one line a step, in the order it did it.

    An event it took, a transition it selected (named by the state it sits in and what it
    listens for, then where it goes), the states it left and entered, and an event nothing
    took. Numbered so the order survives being sorted by key."""
    lines: dict = {}
    for number, step in enumerate(steps, 1):
        kind = step["kind"]
        if kind == "event":
            line = ("event", step["name"])
        elif kind == "discarded":
            line = ("discarded", f"{step['name']} (no active state has a transition that takes it)")
        elif kind == "transition":
            # "" is an eventless transition; None is generated code that did not record it.
            listens = ("(not recorded by this generated code)" if step["event"] is None
                       else step["event"] or "(eventless)")
            goes = ", ".join(step["targets"]) if step["targets"] else "(stays; runs its content)"
            line = ("take", f"in {step['source']}, on {listens} -> {goes}"
                            + (" [internal]" if step["internal"] else ""))
        else:
            line = (kind, step["state"])
        lines[f"{number:03d} {line[0]}"] = line[1]
    return lines


def _joined_steps(steps: list) -> dict:
    """The steps of one explained case as the one `shown` it carries.

    A case with setup steps is a sequence, and what its last step read is partly what the ones
    before it left -- the active states and what was sent -- so each step's lines are labelled by
    step, setup first and the case itself last. A case of one step is shown as it is."""
    if len(steps) <= 1:
        return steps[0] if steps else {}
    joined: dict = {part: {} for part in ("inputs", "happened", "returned", "kept")}
    for number, step in enumerate(steps, 1):
        label = f"step {number:02d} ({'the case' if number == len(steps) else 'setup'})"
        for part, values in step.items():
            joined[part].update({f"{label} {key}": value for key, value in values.items()})
    return joined


def verify_statechart(pack: Pack, binding: dict, module, build: Build,
                      declared, explain: tuple = ()) -> Verification:
    """Replay the pack's cases through the document as one run.

    `explain` names cases to be SHOWN as well as judged (`CaseResult.shown`); asking changes no
    verdict, because what is shown is read after the case was judged on what it sent."""
    examples = pack.examples
    if not examples.ordered:
        return Verification(refusal=(
            "the cases do not declare themselves `ordered`, and a statechart "
            "is replayed rather than recomputed: what a case observes is "
            "partly the result of the cases before it. Reading the file's "
            "line order as a timeline it was never promised would produce a "
            "verdict about an order nobody recorded."))
    # ⚠ A case read as its FIRST announcement is judged on what the host
    # announces in each round, and that is the host's behaviour, not the
    # document's. Unstated, the reading would rest on the one host `verify`
    # happens to model -- the same silent assumption that let `verify` pass
    # a case a platform failed. Refused where it is needed, as `activation`
    # is: a pack whose records never read that way need not say.
    if (any(case.observed == "first" for case in examples.cases)
            and not pack.conventions.host.get("writes")):
        return Verification(refusal=(
            "cases are read as their first announcement (`observed: first`), "
            "and which positions a round announces is the host's to say: the "
            "pack's conventions give no `host.writes`, so there is no host to "
            "model the reading against"))
    # A window is a recorded time too: it moves the clock to its earliest end.
    if build.needs_event_scheduler and not any(
            step.elapsed_window is not None
            for case in examples.cases for step in (*case.before, case)):
        return Verification(refusal=(
            "the document has delayed acts, so it has to be driven through "
            "time, and no case records an `elapsed_ms`. Virtual time would "
            "never move, and every delayed act would be reported as one that "
            "never fired -- a full run, judged, against a document that was "
            "never given the chance to do half of what it does."))

    activation, disagreement = activation_in_force(binding, pack.conventions)
    if disagreement:
        return Verification(refusal=disagreement)
    why = restatement_needs_activation(examples.cases, pack.model, activation)
    if why:
        return Verification(refusal=why)
    return _explore_the_clock(pack, binding, module, build, declared, explain)


#: How many deadlines inside a time a record knows only as a window one document may be played
#: both ways across. Every one doubles the plays, so the number is a budget; past it the run is
#: given up at the next one, as it was before a deadline could be played both ways.
MAX_CLOCK_FORKS = 6


@dataclass
class Played:
    """One play of a statechart's cases, with the clock choices it was made under."""

    verification: Verification
    # None when the run was refused before it began.
    judge: "CaseJudge | None"
    # Judged-or-not step number -> the result that step added, for the steps that added one: the
    # key that lines the plays of one document up, which `Verification.results` cannot (a step a
    # play skipped leaves no entry).
    rounds: dict
    # The deadline inside a window the play stopped at, when it stopped there for lack of a choice.
    fork: "ClockFork | None"


def _explore_the_clock(pack: Pack, binding: dict, module, build: Build, declared,
                       explain: tuple) -> Verification:
    """Play the cases, and play them again wherever a delayed act fell inside a time known only
    as a window, once for each way it could have gone.

    ⚠ A window says the situation was observed somewhere in [min, max]. A machine waiting on an
    act due inside it was, in the run the record describes, either past the act or before it, and
    the cases share one run, so two answers are two machines for every case after. What is known
    is narrower and exact: a case whose reading is the same on every machine the window allows
    is judged, and one that reads differently is not. Giving the whole run up at the first such
    deadline (`ClockLost`) withheld cases the choice never touched -- measured 2026-10-16: every
    case of a component whose setup step lasted 0..40 ms before a 30 ms delay, 7 of 7.

    Each play is the whole run again from the start under one list of choices (fired, not
    fired), because an engine in another process is not copied. A play that stops for lack of a
    choice is replaced by the plays that make it; `MAX_CLOCK_FORKS` bounds how many.
    """
    leaves: list = []

    def walk(plan: tuple) -> None:
        played = _play_statechart(pack, binding, module, build, declared, explain, plan)
        if played.fork is not None and len(plan) < MAX_CLOCK_FORKS:
            walk(plan + (False,))
            walk(plan + (True,))
        else:
            leaves.append((plan, played))

    walk(())
    if len(leaves) == 1:
        (_, played), = leaves
        if played.judge is not None:
            played.judge.attribute()
        return played.verification
    return _agreed_across_the_clock(leaves)


def _kind_of(result) -> str:
    if result is None or not result.judged:
        return "unjudged"
    return "passed" if result.passed else "failed"


def _agreed_across_the_clock(leaves: list) -> Verification:
    """The plays of one document, one per way its deadlines inside windows could have gone, read as
    one verdict: a case is passed if every play passed it, failed if every play failed it, and
    otherwise not judged -- never read off the play that happened to be tried first."""
    base = leaves[0][1]
    verification, judge = base.verification, base.judge
    merged = []
    for step in sorted({step for _, played in leaves for step in played.rounds}):
        seen = [played.rounds.get(step) for _, played in leaves]
        kinds = {_kind_of(result) for result in seen}
        mine = base.rounds.get(step)
        if len(kinds) == 1 and mine is not None:
            merged.append(mine)
            continue
        named = next(result for result in seen if result is not None)
        positions = set()
        for result in seen:
            if result is None:
                continue
            positions.update(result.compared, result.unwritten, result.undetermined)
            positions.update(address for address, _, _ in result.failures
                             if not address.startswith("("))
        readings = ", ".join(sorted(kinds - {"unjudged"})) or "unjudged"
        merged.append(CaseResult(
            name=named.name, undetermined=sorted(positions),
            refusal=(f"a delayed act the machine was waiting on fell inside a time the record "
                     f"gives only as a window, and this case reads differently ({readings}) "
                     f"according to whether it fired before the window closed -- whether it "
                     f"fired is not known, so no answer is claimed")))
    verification.results = merged
    judge.rebuild_refuted()
    judge.attribute()
    return verification


def _play_statechart(pack: Pack, binding: dict, module, build: Build, declared,
                     explain: tuple, plan: tuple) -> Played:
    """One play of the pack's cases through the document, as `verify_statechart` describes it, under
    `plan`: how each deadline that fell inside a window is taken, in the order they come
    (`StatechartRun.settle`)."""
    examples = pack.examples
    inputs = dict(binding.get("inputs") or {})
    outputs = dict(binding.get("outputs") or {})
    # Never empty: `verify` refused a binding naming no event before building
    # anything (`driving_refusals`).
    driving = {n: r for n, r in inputs.items() if r.get("event")}

    verification, bound, writes = open_frame(pack, inputs, outputs)
    judge = CaseJudge(verification, pack, binding, declared, outputs, bound, writes)

    # ⚠ An unresolved input that names an event is one whose SENDING nobody
    # can say: a case may have driven the address it turns out to be, or not.
    # It used to be dropped without a word -- `drive` sends nothing for a rule
    # with no address -- so every case was judged on a machine that had simply
    # never been told, and the run exited green on a binding that cannot ship.
    #
    # The computation path answers an unknown by running both values and
    # keeping what agrees. That cannot be done here: the cases share one run,
    # so two answers to one case are two machines for every case after it,
    # doubling each round. What CAN be asked is narrower and exact -- whether
    # the event could have changed anything. W3C SCXML 3.13 selects
    # transitions from the active configuration only, so while no active state
    # acts on the event, sending it and not sending it leave the same machine
    # and the case is judged either way. From the first moment one could, the
    # run's next configuration is unknown, and every case from there -- that
    # one included -- is withheld rather than judged on a machine that may be
    # somewhere no record drove it.
    open_events = {n: r["event"] for n, r in sorted(inputs.items())
                   if r.get("unresolved") and r.get("event")}
    # Why the run stopped being knowable, once it has.
    lost = ""

    def could_have_moved(where: str) -> str:
        for name, event in open_events.items():
            state = run.acting_on(event, declared)
            if state is not None:
                return (f"input {name!r} has no address yet, and from {where} "
                        f"on its event {event!r} could have reached the "
                        f"machine: state {state!r} was active and acts on it. "
                        f"Whether it was sent depends on the address nobody "
                        f"has named, and the cases share one run, so none "
                        f"from that point is judged")
        return ""

    def withhold(result: CaseResult, case) -> None:
        result.undetermined = sorted(case.expect)
        result.refusal = lost
        verification.results.append(result)

    try:
        run = StatechartRun(module, build, pack.model, payloads=declared.payloads,
                            absence_tokens=pack.conventions.absence_tokens,
                            absent_addresses={r.get("address") for r in driving.values()
                                              if r.get("absent")},
                            trace=bool(explain), plan=plan)
    except VerifyError as exc:
        return Played(Verification(refusal=str(exc)), None, {}, None)

    def reading(name: str, rule: dict, requests) -> object:
        """What one output read as this round, before the binding lands it."""
        # A send is the channel to prefer and is asked first. Failing that,
        # the document's own declared output variable -- and failing THAT,
        # nothing, because the only places left are ones the document never
        # said anybody could read.
        if rule.get("sent"):
            return sent_value(name, rule, requests)
        if name in declared.outputs:
            return landing.document_name(run.declared_value(name), declared.types.get(name),
                                         declared.variants_of(name))
        raise VerifyError(
            f"output {name!r} is bound to no `sent`, and the "
            f"document does not declare it `sce:direction=\"out\"` "
            f"either. What is left is the active configuration, "
            f"and a state is not an output: asserting on one would "
            f"break when a state is renamed or split while the "
            f"document went on doing the same thing")

    # Only `held` is read here: a statechart keeps its own memory in states,
    # and what the binding remembers for it is the slots `hold_last` names.
    history = History()
    # The protocol state a `protocol` rule that `carries` reads, case to case (it needs an order).
    latches = Latches(pack.conventions, pack.model) if examples.ordered else None
    failed: set = set()
    # Case -> what each of its steps showed so far, for the cases `explain` names (`_joined_steps`).
    steps_shown: dict = {}
    # What each address held after the rounds so far. Kept on every round,
    # judged or skipped: the platform's values move whether or not a case of
    # ours is being judged.
    last_given: dict = {}
    planted = Planted(bound)

    def read_round(requests, judged: bool) -> SimpleNamespace:
        """What the machine's sends say every output is, read WITHOUT
        committing anything -- a judged step may be read at several moments
        and only the one chosen moves the slots (`hold_last`, `Planted`).

        ⚠ A `hold_last` position is the SLOT's memory, and a slot does not
        know which rounds a record calls setup: a value written while the
        machine was being set up is what it holds when the judged round
        writes nothing. So these are landed on EVERY round, through the rule
        the computation path applies (`_held`). This path used to skip it --
        `check` accepted a statechart binding with `hold_last`, and `verify`
        then reported each case whose round sent nothing as a value "the map
        has no entry for".

        A setup round is not failed on what it read, so an output that cannot
        be read there is taken as having written everywhere it may -- a
        planted value there is then not trusted to have survived, which is
        the side that claims less.
        """
        now, unreadable = {}, set()
        for name, rule in outputs.items():
            if rule.get("unresolved") or rule.get("internal"):
                continue
            try:
                now[name] = reading(name, rule, requests)
            except VerifyError:
                if judged or rule.get("hold_last"):
                    raise
                unreadable.update(written_positions({name: rule})[0])
        held_now = {name: _held(name, rule, now[name], history)
                    for name, rule in outputs.items() if name in now
                    and rule.get("hold_last")}
        fresh = unreadable.union(
            *(positions_written_now(outputs[n], v) for n, v in now.items()))
        # What the document left in each position, read for a setup round too: a component
        # that `announces_old_off` publishes what its slot held before the round, and a setup
        # round is where the slot was moved to the event the judged round moves it from. A
        # position that cannot be read in a setup round is not a claim, so it is left out.
        published: dict = {}
        for name, rule in outputs.items():
            if rule.get("unresolved") or rule.get("internal") or name not in now:
                continue
            if name in held_now:
                if held_now[name] is _NOT_WRITTEN:
                    # Nothing held yet: the slot is not written at all.
                    continue
                value = held_now[name]
            else:
                value = now[name]
            try:
                published.update(output_values(name, rule, value))
            except VerifyError:
                if judged:
                    raise
        produced: dict = {}
        stood_in: set = set()
        if judged:
            produced.update(published)
            surviving = planted.surviving(fresh)
            produced.update(surviving)
            stood_in = set(surviving)
        return SimpleNamespace(held_now=held_now, fresh=fresh, published=published,
                               produced=produced, stood_in=stood_in)

    def meets(case, read) -> bool:
        """Whether every position the case expects reads as it expects."""
        return all(address in read.produced
                   and _same(want, read.produced[address], _field_at(pack.model, address))
                   for address, want in case.expect.items())

    machine_reads = set().union(*(rule_addresses(rule, latches) for rule in driving.values()))
    # Whether a delivery of the step being run moved the machine (`host_rounds`).
    step_moved = False
    # Which step added the result that stands last, and the deadline inside a window this play
    # stopped at, if it did (`_explore_the_clock`).
    rounds: dict = {}
    fork = None
    step_no = -1
    for step_no, (case, owner, judged, part) in enumerate(
            host_rounds(examples, pack.model, pack.conventions.host, machine_reads)):
        if len(verification.results) > len(rounds):
            rounds[step_no - 1] = verification.results[-1]
        if part == 0:
            step_moved = False
        # Under `on-change` the host runs the component only for an input
        # that changed; a record restating a value delivers nothing.
        #
        # ⚠ This also settles what a restatement's `elapsed_ms` is measured
        # from, which used to be refused as unknowable: a restatement that
        # reaches nothing restarts nothing, so no SITUATION is dated from one.
        # What its `elapsed_ms` says is how long the record waited after the
        # case before it, and a case that only waits is read so (below).
        # A binding that does not say `activation` never gets here with a
        # restatement -- the run is refused before it starts.
        unchanged = unchanged_drives(case, last_given, pack.model)
        # A drive upstream that the record shows reaching an input the machine reads is told
        # to the machine as that input's change (`upstream_effects`).
        effects = upstream_effects(case, last_given, pack.model, machine_reads, examples.independent)
        hidden = unaccounted_drives(case, pack.model, machine_reads, examples.independent)
        remember_given(case, last_given)
        # Before the round: the record's writes land first, the document's
        # after them.
        planted.plant(case, owner)
        # What the slots hold as the round starts: the host's cache was the planted one when it
        # decided whether to announce the old event off (`first_announcement`).
        slots_before = dict(planted.values)
        if id(owner) in failed:
            continue
        result = CaseResult(name=owner.name)
        # What this step's events were, and every send it made at each instant it was read at:
        # kept for `--explain` only, and begun clean so a step shows nothing of the one before.
        run.take_delivered()
        run.take_trace()
        trace: list = []
        # (lo, hi, what arrived) when the first announcement came before the
        # window or never came in it.
        arrival = None
        if lost:
            if judged:
                withhold(result, case)
            continue
        try:
            # ⚠ EVERY driven address, in the order the record drove them. This
            # was `any(run.drive(...) for rule in ...)`, which stops at the
            # first rule that sends -- so a case that drove two addresses told
            # the machine about one, in the order the BINDING happened to list
            # them. Every case this suite had drove a single address, so it
            # never showed; the first real document whose rule needs two
            # inputs to move together failed each such case with the second
            # event never sent.
            #
            # ⚠ An open event can only have been sent at an address this case
            # DROVE, so a case that drove nothing sent none. Where among them
            # is unknown -- so the machine is asked at every configuration it
            # passes through while being driven: before the first send and
            # after each one.
            where = f"case {owner.name or '(unnamed)'!r}"
            lost = could_have_moved(where) if (case.drove or effects) else ""
            moved = False
            told: set = set()
            for address in dict.fromkeys([*(case.drove or ()), *effects]):
                if address in unchanged:
                    continue
                for name, rule in driving.items():
                    if lost:
                        break
                    if address not in rule_addresses(rule, latches):
                        continue
                    if rule.get("protocol"):
                        # One telling per round: the protocol reads every address it draws on
                        # at once, so a round that delivered two of them is told once.
                        if name in told:
                            continue
                        told.add(name)
                        if run.drive_protocol(name, rule, case, latches):
                            moved = True
                            lost = could_have_moved(where)
                    elif run.drive(rule, case):
                        moved = True
                        lost = could_have_moved(where)
            step_moved = step_moved or moved
            if lost:
                if judged:
                    withhold(result, case)
                continue
            # ⚠ The last delivery of a step the host runs in several (`host_rounds`) changed a
            # value and sent the machine nothing: the host still ran that round and wrote what
            # it writes in every round, and an earlier delivery of the same step moved the
            # machine, so there IS a round of this case to judge -- read as one with no events.
            if not moved and not (judged and step_moved):
                if not judged:
                    # A setup step that moves nothing this document listens
                    # for leaves the machine as it was. That is a fact about
                    # the setup, and nothing is claimed on it.
                    # ⚠ Its TIME still passes, when the record states it: a
                    # delayed act pending across the step is that much
                    # nearer, whether or not the step reached the machine.
                    if case.elapsed_window is not None:
                        run.observe(case)
                        run.recorder.take()
                    continue
                # ⚠ A case that drove nothing this document listens for is
                # NOT a pass. Reading the machine afterwards would report
                # whatever the previous case left, attributed to this one.
                #
                # ⚠ Except the case that only WAITS. Its drive restates what the platform
                # already held, so under `on-change` nothing reaches the document -- and
                # the record still reads the component `elapsed_ms` later, because the
                # situation it reads is the one an earlier round started: a delayed act the
                # machine is waiting on. The harness waited, and the component answered when
                # the act fired. That is attributable (the act is pending, the window says
                # when it was read, and an announcement is read only if it arrives in it),
                # which "whatever the previous case left" is not. Measured 2026-10-15: a
                # case "after timeout" restates the value the case before it drove, expects
                # the output to have changed 1000 ms later, and was withheld.
                #
                # ⚠ `elapsed_ms` of such a case is how long the record waited AFTER the case
                # before it, from where the clock stood (`observe` advances by it): the
                # restatement started no situation, so the number cannot be the situation's
                # age, and the record is the one place that says how long the harness waited.
                restated = bool(unchanged) and unchanged >= set(case.drove)
                waits = (restated and case.elapsed_window is not None
                         and run.waiting_on_a_delayed_act())
                if not waits:
                    if restated:
                        raise VerifyError(
                            f"drove {sorted(unchanged)} at the value(s) they "
                            f"already held, and under `activation: on-change` an "
                            f"unchanged input reaches nothing: no input of this "
                            f"case reaches the document, so there is no round of "
                            f"its to judge")
                    raise VerifyError(
                        f"drove {list(case.drove) or 'nothing'}, and no input "
                        f"rule turns any of that into an event this document "
                        f"receives")
            # ⚠ AFTER the drive and BEFORE the reading. The drive is what
            # starts the situation whose age `elapsed_ms` states, and the
            # reading is what that age dates -- so a delayed act reaches the
            # machine in between, which is the whole point of it having one.
            if judged and case.observed == "first":
                # ⚠ The record's reading is the FIRST announcement after the
                # drive: the first round that writes a position the case
                # expects, whatever it writes there. The host this models
                # writes every position its rule writes that round -- every
                # one, for a rule that answers when nothing was sent, and
                # none, for a `hold_last` rule handed a value its map lacks.
                # So the drive's own round announces at 0 ms unless every
                # expected position holds; a case whose window opens later
                # asserted an answer that arrives later, and an announcement
                # before it is the one the harness judged.
                #
                # ⚠ This read the drive's round alone, which is right only
                # while every expected position is written in every round.
                # A position that holds until a delayed act writes it was
                # read as announced at 0 ms, so a document written to
                # announce late could not be told from one announcing early.
                lo, hi = case.elapsed_window or (0, 0)
                expected = set(case.expect)
                taken, read, heard_at = [], None, None
                for moment in run.moments(case, from_drive=True):
                    step = run.recorder.take()
                    taken += step
                    trace.append((moment, step))
                    read = read_round(taken, judged)
                    if read_round(step, judged).fresh & expected:
                        heard_at = moment
                        break
                if heard_at is None:
                    arrival = (lo, hi, f"none by {hi:g} ms")
                elif heard_at < lo:
                    arrival = (lo, hi, f"at {heard_at:g} ms")
                run.settle()
            elif judged and case.elapsed_window is not None:
                # The first moment in the window that meets the case is the
                # one the record read (`StatechartRun.moments`); failing
                # every one, the window's end.
                taken: list = []
                read = None
                for moment in run.moments(case):
                    step = run.recorder.take()
                    taken += step
                    trace.append((moment, step))
                    read = read_round(taken, judged)
                    if meets(case, read):
                        break
                run.settle()
            else:
                run.observe(case)
                step = run.recorder.take()
                trace.append((0, step))
                read = read_round(step, judged)
            # Only the moment chosen is committed: what a slot holds and what
            # the record planted move once, as they do in the one run the
            # record describes.
            for name, value in read.held_now.items():
                if value is not _NOT_WRITTEN:
                    history.held[name] = value
            planted.overwritten(read.fresh)
            if explain and any(part in owner.name for part in explain if owner.name):
                # Every step the case took that reached the machine, setup included: what a case
                # reads is partly what the steps before it left, and that is the question asked.
                steps_shown.setdefault(id(owner), []).append(
                    _shown_statechart(run, declared, trace, read))
            if not judged:
                # What the machine sent while being set up is not what the
                # case is judged on: the case's own round starts clean. What it left in
                # the slots is what the judged round moves them from.
                history.published.update(read.published)
                history.started = True
                continue
            produced, stood_in = read.produced, read.stood_in
            if case.observed == "first":
                # ⚠ A case read as its FIRST announcement is judged on what the host
                # publishes first, and for a slot that `announces_old_off` that is the old
                # event off, not the state the round ends in. The pure path read this
                # (`first_announcement`); a statechart's slots move the same way, and
                # judging only the end state failed each case of a component whose event
                # slot changes from one event to another (measured 2026-10-14: 20 of 270).
                produced = dict(produced, **first_announcement(
                    pack.model, history, produced, frozenset(), slots_before))
            history.published.update(read.published)
            history.started = True
            result.shown = _joined_steps(steps_shown.pop(id(owner), []))
        except RunLost as exc:
            # Not this case's failure to be driven: the run itself stopped
            # being the design's, or knowable, as it does for an open event
            # (`lost`): a deadline inside a window, a macrostep the engine cut,
            # an error nothing answered.
            lost = f"at {case.name or '(unnamed)'!r}: {exc}"
            if isinstance(exc, ClockFork):
                fork = exc
            if judged:
                withhold(result, case)
            # A setup step records nothing of its own: its case's judged
            # round reaches `lost` and is withheld there, once.
            continue
        except VerifyError as exc:
            # A setup step that cannot be driven leaves the case unjudgeable,
            # and says which step it was.
            result.refusal = str(exc) if judged else f"{case.name}: {exc}"
            verification.results.append(result)
            failed.add(id(owner))
            continue
        # After the round was driven, observed and its sends taken, so the
        # machine is where the record left it either way.
        if not withhold_unreceived(result, case, pack.model, hidden):
            if arrival is not None:
                # A failure of WHEN, beside any of what: the harness asserts
                # the arrival time too, and an answer before the window is
                # not the one it waited for, whatever it said -- nor is a
                # wait that nothing answered.
                lo, hi, arrived = arrival
                result.failures.append(("(first announcement)",
                                        f"between {lo:g} and {hi:g} ms after the drive",
                                        arrived))
            judge.judge(result, case, produced, planted=stood_in,
                        released=unreceived_drives(case, pack.model))
        verification.results.append(result)
    if len(verification.results) > len(rounds):
        rounds[step_no] = verification.results[-1]
    return Played(verification, judge, rounds, fork)


@contextlib.contextmanager
def _scratch():
    """One directory for everything a run writes, gone when the run ends.

    ⚠ A run writes the document's generated lowering and, for a document
    with open values, a copy of the document itself -- and both used to be
    left in the system temp directory, one pair per run. A document is often
    somebody's specification in executable form: measured 2026-09-25, 3,313
    such directories had piled up on one machine from a day of runs. So the
    run owns its scratch, and nothing it wrote outlives it.

    ⚠⚠ The interpreter is put back as well. Loading the lowering adds the
    scratch to `sys.path` and registers its package in `sys.modules`; a
    long-lived caller -- the MCP server answers every request in one process
    -- otherwise kept one import root and one package per run it had ever
    made, each pointing at a directory that no longer exists.
    """
    with tempfile.TemporaryDirectory(prefix="sce_verify_") as name:
        root = pathlib.Path(name)
        path_before = list(sys.path)
        try:
            yield root
        finally:
            sys.path[:] = [p for p in sys.path if p in path_before or not _under(p, root)]
            for key in [k for k, m in sys.modules.items() if _under(getattr(m, "__file__", None), root)]:
                del sys.modules[key]


def _under(path, root: pathlib.Path) -> bool:
    if not path:
        return False
    candidate = pathlib.Path(path)
    return candidate == root or root in candidate.parents


def verify(pack: Pack, binding_path: pathlib.Path,
           codegen: pathlib.Path | None = None,
           backend: str = "python", explain: tuple = ()) -> Verification:
    """Run every example case against the bound document.

    `explain` names cases to be SHOWN, not only judged: every case whose name contains one of
    these strings carries, on its result, the inputs the binding handed the document, every value
    the document returned that round, and what it kept afterwards (`CaseResult.shown`). Judging is
    unchanged by it.

    ⚠ The document's machine is not started in this process. The generated
    module is imported by a worker (`sandbox`) that `process.reaping` closes when
    this call ends, so a design that loops, grows or crashes costs this call and
    not the server that made it. A worker that is stopped mid-run ends the run
    with a refusal that says so, and says it is about the machine that ran it,
    not about the document: a second run may differ."""
    with process.reaping(), _scratch() as root:
        try:
            return _verify(pack, binding_path, codegen, backend, root, explain)
        except sandbox.WorkerStopped as stopped:
            return Verification(refusal=(
                f"{stopped}. That is a fact about the machine that played the document, "
                f"not a verdict on it: another machine, or another run, may play it "
                f"further."), backend=backend)


def _verify(pack: Pack, binding_path: pathlib.Path, codegen: pathlib.Path | None,
            backend: str, root: pathlib.Path, explain: tuple = ()) -> Verification:
    from .check import read_document  # local: only verification needs it

    if backend not in DRIVEN_BACKENDS:
        return Verification(refusal=(
            f"{backend!r} is a backend the product EMITS and this verifier "
            f"cannot DRIVE. It drives {', '.join(sorted(DRIVEN_BACKENDS))}, "
            f"whose generated form imports into this process and whose "
            f"runtime is reachable from it -- the document becomes an object "
            f"and driving it is calling methods. Another backend is a build "
            f"and a separate process, so it needs three things nothing here "
            f"has: a build step for that language, a host program that stands "
            f"the engine up and registers what a verifier registers, and a "
            f"wire carrying each case's inputs in and each reading out. Until "
            f"those exist, running it would report a verdict about a program "
            f"nobody started."))
    binding = read_binding(binding_path, pack)
    document = (binding_path.parent / binding["document"]).resolve()
    declared = read_document(document)
    if declared.kind not in (CALLABLE_KINDS | STATECHART_KINDS):
        return Verification(refusal=(
            f"{document.name} declares kind {declared.kind!r}. This verifier "
            f"drives {', '.join(sorted(CALLABLE_KINDS))}, whose generated shape "
            f"is one function per output -- beside a holder when the document "
            f"keeps values -- and "
            f"{', '.join(sorted(STATECHART_KINDS))}, which it drives by events. "
            f"Another kind is another calling convention, and guessing at one "
            f"would produce a verdict about something that was never run."))
    # ⚠ Before anything is built, and in `check`'s own words. Each of these
    # is a rule no case could get past -- and on a statechart, one the run
    # used to get past SILENTLY: a value an input rule computed was dropped
    # and the event sent bare, so a guard comparing it compared what the
    # variable started as, and the verdict blamed the document.
    stopped = (driving_refusals(declared, dict(binding.get("inputs") or {}))
               + closed_value_refusals(declared, dict(binding.get("outputs") or {}), pack.model))
    if stopped:
        return Verification(refusal="\n".join(f"{where}: {why}"
                                              for where, why in stopped))

    examples = pack.examples
    if not (examples and examples.present and examples.cases):
        return Verification(refusal=(
            "the pack has no examples, so there is nothing to run the document "
            "against. A document that passes no cases has not been shown to "
            "work; it has been shown to compile."))
    if not examples.valued:
        return Verification(refusal=(
            "the cases name the addresses they touch but not the values, so "
            "the document cannot be driven by them."))

    codegen = pathlib.Path(codegen) if codegen else _default_codegen()
    # The lowering is imported as a package named after its directory, so the
    # name is the scratch's own -- unique per run, an identifier by
    # construction.
    into = root / root.name
    into.mkdir()
    source_dir = root / "source"
    source_dir.mkdir()
    # A statechart's open decisions sit on states and transitions, which a
    # placeholder cannot stand in for; it is built as written and refused by
    # the product in its own words, as before.
    source = (document if declared.kind in STATECHART_KINDS else
              verification_source(document, declared, source_dir))
    withheld = withheld_outputs(declared) if source != document else {}
    build = generate(source, codegen, into, backend)
    if build.refusal:
        return Verification(refusal=build.refusal)
    # ⚠ The generated module imports each `<sce:import>` as a sibling, and the
    # generator builds only the document it was handed. Without this every
    # document importing an enumeration died on its own import line, before a
    # case ran -- a crash that named the generated module, not the import.
    for imported in imports_of(document):
        built = generate(imported, codegen, into, backend)
        if built.refusal:
            return Verification(refusal=(
                f"{imported.name}, which {document.name} imports, could not "
                f"be built: {built.refusal}"))
    try:
        module = sandbox.load_module(into, document)
    except VerifyError as exc:
        return Verification(refusal=str(exc))

    if declared.kind in STATECHART_KINDS:
        run = verify_statechart(pack, binding, module, build, declared, explain)
        run.backend = backend
        return run

    inputs = dict(binding.get("inputs") or {})
    outputs = dict(binding.get("outputs") or {})
    verification, bound, writes = open_frame(pack, inputs, outputs, backend)
    verification.unresolved_outputs = dict(sorted(withheld.items()))
    judge = CaseJudge(verification, pack, binding, declared, outputs, bound, writes)

    # A latch carries state between cases, so it exists only when the pack says
    # the cases are a timeline. Without that, `None` here is what makes the
    # refusal above fire rather than reading file order as an order.
    latches = Latches(pack.conventions, pack.model) if examples.ordered else None
    history = History() if examples.ordered else None

    # ⚠ Needing the round before is a property of the BINDING against the
    # PACK, knowable before a single case runs -- and it would refuse every
    # case identically. So it is said once, up front, rather than repeated as
    # many times as there are cases.
    # ⚠ An unresolved INPUT must never be driven from a value nobody
    # supplied -- a verdict would then be about that value. It used to stop
    # the whole run for that reason, and that was right about the premise and
    # too wide in the conclusion: a value nobody supplied is not needed to ask
    # whether the answer DEPENDS on it. A boolean input has two values; every
    # case runs under both, and a position that comes out the same either way
    # is judged -- a stronger claim than a pass under one guessed address, not
    # a weaker one. Only a position that differs is withheld.
    #
    # This is the rule `CaseResult.refusal` already states, one level down:
    # a refusal belongs to the smallest thing it is actually about.
    #
    # What still refuses, and why:
    #   not a BOOL   a number or a text has no two values to try; any choice
    #                would be invented
    #   a MEMORY     (`previous_of` / `state_of` of it) would carry an unknown
    #                forward into rounds that never read it
    #   too many     every one doubles the runs; past the cap the report would
    #                be a cost nobody asked for
    #
    # ⚠ "Not a bool" is read from the DOCUMENT's declaration. It was read from
    # the binding's `number: true`, so an open input feeding a text was run as
    # though it were False and then True -- two values the document's own
    # declaration says it can never receive.
    #
    # An unresolved OUTPUT is narrower: the rest runs, and only the positions
    # it could have written are withheld (`CaseJudge`).
    open_inputs = verification.unresolved
    numbers = sorted(n for n in open_inputs
                     if delivery.document_class(declared.types.get(n)) != "bool")
    remembered = sorted(n for n, r in inputs.items()
                        if r.get("previous_of") in open_inputs
                        or r.get("state_of") in open_inputs
                        or (n in open_inputs
                            and (r.get("previous_of") or r.get("state_of"))))
    if numbers or remembered or len(open_inputs) > MAX_OPEN_INPUTS:
        why = (f"the document declares {', '.join(numbers)} as something other "
               f"than a truth value, which has no two values to try" if numbers else
               f"{', '.join(remembered)} would carry an unresolved value into "
               f"a later round" if remembered else
               f"{len(open_inputs)} unresolved inputs would need "
               f"{2 ** len(open_inputs)} runs of every case (the cap is "
               f"{MAX_OPEN_INPUTS})")
        return Verification(refusal=(
            f"the binding does not say which address feeds "
            f"{', '.join(sorted(open_inputs))}, and {why}. Nothing can be run "
            f"until it does:\n  "
            + "\n  ".join(f"{n}: {w}" for n, w in sorted(open_inputs.items()))))
    unknown = sorted(open_inputs)
    # Every value the unresolved inputs could jointly take. With none it is a
    # single empty assignment, and the run below is exactly what it was.
    assignments = [dict(zip(unknown, bits)) for bits in
                   itertools.product((False, True), repeat=len(unknown))]

    # ⚠ There is deliberately NO monotonicity check on the clock. One was
    # written, on the reading that `elapsed_ms` is a moment on a timeline, and
    # the data refused it: the field is how long the SITUATION had held, so it
    # restarts whenever the situation does and going backwards is ordinary.
    # The check would have refused a whole component's records as broken.

    # ⚠ A document that keeps values between activations is driven through
    # its HOLDER -- one per run, one `update` per round, setup steps included
    # -- because only the holder keeps what the next round reads. Calling each
    # output's function on its own would hand it no kept value at all.
    holder = build.holder
    if holder:
        activation, disagreement = activation_in_force(binding, pack.conventions)
        if disagreement:
            return Verification(refusal=disagreement)
        if activation is None:
            # An incomplete binding, which `check` refuses in these words.
            return Verification(refusal=activation_unsaid(document.name))
        if activation != "on-change":
            # A complete binding this verifier cannot replay: its own refusal.
            return Verification(refusal=(
                f"{document.name} keeps values from one activation to the next "
                f"(it reads previous()), and the binding says it runs "
                f"{activation!r}. What `previous(x)` means is the value one "
                f"ACTIVATION ago, and these records can replay only one kind: "
                f"one activation per recorded case, which is `activation: "
                f"on-change`. Under `periodic` the records cannot stand in for "
                f"the activations that happened between them."))
        if not examples.ordered:
            return Verification(refusal=(
                f"{document.name} keeps values from one activation to the next "
                f"(it reads previous()), and the examples do not declare "
                f"themselves `ordered`. Without an order there is no activation "
                f"before this one, and reading the file's order as a timeline "
                f"would be reading a promise nobody made."))

    if not examples.ordered:
        needs_history = sorted(
            [n for n, r in inputs.items()
             if r.get("previous_of") or r.get("state_of") or r.get("protocol")]
            + [n for n, r in outputs.items() if r.get("hold_last")])
        if needs_history:
            return Verification(refusal=(
                f"rule(s) {', '.join(needs_history)} need the round before "
                f"them, and the examples do not declare themselves `ordered`. "
                f"Without an order there is no previous round, and reading the "
                f"file's order as a timeline would be reading a promise nobody "
                f"made."))

    # The names the module gives this document's inputs, output functions and
    # record fields, read from the module rather than re-derived -- see
    # `_host_names`.
    parameters = _host_names(module, "parameters")
    functions = _host_names(module, "functions")
    fields = _host_names(module, "fields")

    def argument(name: str) -> str:
        spelled = parameters.get(name)
        if spelled is None:
            raise VerifyError(
                f"input {name!r}: the binding names it and the document "
                f"declares no input of that name, so there is no parameter to "
                f"pass it as")
        return spelled

    # ⚠ WHETHER A ROUND HAPPENS AT ALL. Under `on-change` the host runs the
    # document only when an input the binding READS changed; a case whose
    # drives reach none of them runs nothing, and a host whose writes the
    # pack states (`host.writes`) then announces nothing either. This path
    # computed every case regardless, so a document that wrote a constant
    # passed a case changing only an input the binding did not read -- while
    # the platform ran nothing and the test's wait went unanswered (measured
    # 2026-09-27, one case of one component; the statechart path already
    # refused such a case). Known only where the pack states its host.
    activation, disagreement = activation_in_force(binding, pack.conventions)
    if disagreement:
        return Verification(refusal=disagreement)
    # In `check`'s words: a clock no round of this host can read is a
    # verdict about a host that does not exist (`check.clock_refusals`).
    clocks = clock_refusals(binding, activation, declared.kind)
    if clocks:
        name, why = clocks[0]
        return Verification(refusal=f"input {name!r}: {why}")
    rounds_are_known = (activation == "on-change"
                        and bool(pack.conventions.host.get("writes")))
    read_addresses = set().union(*(addresses_of(r) for r in inputs.values()))
    last_given: dict = {}

    failed: set = set()
    # One holder per joint value of the unresolved inputs -- one when there
    # are none -- each driven through every round under its own value.
    #
    # ⚠ That is sound only while the holders AGREE on what they keep. Driving
    # a constant value per holder tries two timelines of an unknown input, not
    # every one; but if every holder ends a round keeping the same values, the
    # round's kept values did not depend on the unknown at all, so no timeline
    # could have reached a different state -- and the next round starts from
    # one known state again. The first round after which they disagree is
    # where the kept values stop being known, and every later round is refused
    # rather than judged on a state that only one of the guesses reached.
    worlds = ([getattr(module, holder["new"])() for _ in assignments]
              if holder else None)
    # Why what the document kept is no longer known, once it is not.
    lost = ""
    planted = Planted(bound)
    # ⚠ A step the host runs in several deliveries is several activations (`host_rounds`): each
    # computes from the inputs as they stand after its delivery, moves what the document keeps
    # and lands what it writes, and the case is judged on the last.
    for case, owner, judged, part, source in host_rounds(
            examples, pack.model, pack.conventions.host, read_addresses, sources=True):
        if id(owner) in failed:
            continue
        # Before the round: the record's writes land first, the document's
        # after them.
        planted.plant(case, owner)
        # What the slots hold as the round starts: the document's own writes of this round
        # will take a planted value away (`Planted.overwritten`), and the host's cache was
        # the planted one when it decided whether to announce the old event off.
        slots_before = dict(planted.values)
        result = CaseResult(name=owner.name or "(unnamed)")
        hidden = unaccounted_drives(case, pack.model, read_addresses, examples.independent)
        if rounds_are_known:
            if (not examples.ordered and part == 0
                    and source is (owner.before[0] if owner.before else owner)):
                # ⚠ Cases that do not declare an order do not say what ran
                # before them, so the first step of each is a change. Its own
                # setup steps ARE ordered. Comparing with the previous case in
                # the file failed forty-one cases the platform passed: the
                # file's order read as a run nobody recorded.
                last_given.clear()
            unchanged = unchanged_drives(case, last_given, pack.model)
            remember_given(case, last_given)
            reached = [a for a in dict.fromkeys(case.drove or ())
                       if a in read_addresses and a not in unchanged]
            # A drive this component does not receive at all is withheld when
            # the case is judged (`withhold_unreceived`), not failed here: its
            # effect may arrive through a component this document cannot see.
            if (case.drove and not reached
                    and not unreceived_drives(case, pack.model)):
                if judged:
                    silent = (f"nothing announced: the case drove "
                              f"{sorted(set(case.drove))}, and no input the "
                              f"binding reads changed, so the host ran nothing")
                    # ⚠ Failed AT the positions the case waited on, not at a
                    # pseudo-position: what a position the document decides
                    # fails on is the guesses behind it, and a failure nobody
                    # can blame reads in the gap report as a guess nothing
                    # compared. Measured 2026-09-28: a document writing an
                    # undecided output as a constant failed both cases that
                    # changed only the input the platform decides it by, and
                    # the author's guess about that output came back
                    # "untested".
                    ours = [a for a in sorted(case.expect) if a in judge.bound]
                    for address in ours:
                        result.failures.append((address, case.expect[address], silent))
                        result.compared.append(address)
                    if not ours:
                        result.failures.append(("(announcement)",
                                                "a write after the drive", silent))
                    verification.results.append(result)
                # No round: nothing the document keeps moves either.
                continue
        # Two passes, because a rule about the previous round names ANOTHER
        # input, and on the first round it may have to fall back to what that
        # input reads now. One pass would have to evaluate them in an order
        # nothing declares.
        try:
            plain = {n: r for n, r in inputs.items()
                     if not (r.get("previous_of") or r.get("state_of"))
                     and n not in open_inputs}
            values = {n: input_value(n, r, case, latches, pack.model, history,
                                     pack.conventions, declared.types.get(n),
                                     declared.variants_of(n))
                      for n, r in plain.items()}
            for n, r in inputs.items():
                if n in values or n in open_inputs:
                    continue
                got = input_value(n, r, case, latches, pack.model, history,
                                  pack.conventions, declared.types.get(n),
                                  declared.variants_of(n))
                if got is _UNSEEN:
                    target = r["previous_of"]
                    if target not in values:
                        return Verification(refusal=(
                            f"input {n!r}: reads the previous value of "
                            f"{target!r}, which this binding does not declare"))
                    got = values[target]
                values[n] = got
            stale = sorted(n for n, v in values.items() if v is _UNDETERMINED)
            if stale:
                raise VerifyError(
                    f"input(s) {', '.join(stale)} read back an earlier output "
                    f"that depended on unresolved input(s) "
                    f"{', '.join(unknown)}, so this round has no known input")
        except VerifyError as exc:
            # This case could not be driven. The next one still might. A setup
            # step that cannot be driven leaves its case unjudgeable, and says
            # which step it was.
            result.refusal = str(exc) if judged else f"{case.name}: {exc}"
            verification.results.append(result)
            failed.add(id(owner))
            if worlds is not None and not lost:
                # ⚠ The next one might NOT, when the document keeps values:
                # the activation that did not happen is one the kept values
                # never saw, and every later round would start from a state
                # the host could not have been in.
                lost = (f"round {case.name!r} could not be driven, so what "
                        f"the document kept from then on is not known")
            continue
        kwargs = {argument(n): v for n, v in values.items()}
        # With a holder, ONE activation per round computes every output, and
        # each output is read from the record it returns.
        records = None
        if worlds is not None:
            if lost:
                result.refusal = lost if judged else f"{case.name}: {lost}"
                verification.results.append(result)
                failed.add(id(owner))
                continue
            try:
                records = [getattr(w, holder["update"])(
                               **kwargs, **{argument(k): v for k, v in a.items()})
                           for w, a in zip(worlds, assignments)]
            except TypeError as exc:
                return Verification(refusal=(
                    f"the document's holder would not take the bound inputs "
                    f"({exc})"))
            # What each world kept, copied out of the process that holds it.
            kept = [sandbox.state_of(w) for w in worlds]
            if explain and any(part in owner.name for part in explain if owner.name):
                # ⚠ Only for a case somebody asked to see, because each copy crosses a process
                # boundary. The first world: with no unresolved input there is exactly one.
                result.shown = {
                    "inputs": dict(values),
                    "returned": sandbox.state_of(records[0]),
                    "kept": kept[0],
                }
            if any(state != kept[0] for state in kept[1:]):
                lost = (f"after round {case.name!r} what the document kept "
                        f"depends on unresolved input(s) {', '.join(unknown)}, "
                        f"so no later round starts from a known state")
        produced: dict = {}
        undetermined: set = set()
        shown_outputs: dict = {}
        wanted = bool(explain) and any(part in owner.name for part in explain if owner.name)
        for name, rule in outputs.items():
            if rule.get("unresolved"):
                # It has nowhere to land yet. The document still computes it,
                # and saying so would be reporting a gap the author declared.
                continue
            if name in withheld:
                # ⚠ Built from a placeholder so the rest could run. Its value
                # is not the document's answer and is never compared -- every
                # position it writes is withheld, and a later round reading it
                # back is withheld too.
                if history is not None:
                    history.outputs[name] = _UNDETERMINED
                undetermined.update(written_positions({name: rule})[0])
                continue
            fn_name, field_name = functions.get(name), fields.get(name)
            fn = (None if records is not None or fn_name is None else
                  getattr(module, fn_name, None))
            produces = ((field_name is not None and hasattr(records[0], field_name))
                        if records is not None else fn is not None)
            if not produces:
                if not rule.get("internal"):
                    return Verification(refusal=(
                        f"output {name!r}: the binding names it and the "
                        f"document does not produce it"))
                continue
            try:
                # One run per joint value of the unresolved inputs -- a single
                # run when there are none, which is the run as it always was.
                runs = ([getattr(r, field_name) for r in records]
                        if records is not None else
                        [fn(**kwargs, **{argument(k): v for k, v in a.items()})
                         for a in assignments])
                computed = runs[0]
                settled = all(r == computed for r in runs[1:])
                if wanted:
                    # A pure computation exposes only the outputs the binding names, each by its
                    # own function, so that is all there is to show of it.
                    shown_outputs[name] = computed
                if history is not None:
                    # ⚠ Remembered RAW, before the binding maps it. What a
                    # later round feeds back is the document's own value, not
                    # the platform symbol it lands as -- mapping first would
                    # hand the document a word it never produced.
                    history.outputs[name] = computed if settled else _UNDETERMINED
                # ⚠ AFTER what is fed back is remembered, and before anything lands: an
                # enumeration's member lands by its variant's name (`landing.document_name`),
                # and the document is handed back the member it produced, not that name.
                runs = [landing.document_name(r, declared.types.get(name),
                                              declared.variants_of(name)) for r in runs]
                if wanted:
                    shown_outputs[name] = runs[0]
                # Where the document wrote this round, in any run: a planted
                # value there no longer survives. Taken before `_held`, which
                # replays an older write the record may since have planted over.
                planted.overwritten(set().union(
                    *(positions_written_now(rule, r) for r in runs)))
                if rule.get("hold_last"):
                    # ⚠ The slot, not the document, holds. A component that
                    # does not write a slot leaves what it held, so a value
                    # with no entry in `map` writes the last one this rule
                    # wrote -- and, before there is one, writes nothing.
                    runs = [_held(name, rule, r, history) for r in runs]
                written = [{} if r is _NOT_WRITTEN else output_values(name, rule, r)
                           for r in runs]
                if (rule.get("hold_last") and runs[0] is not _NOT_WRITTEN
                        and all(r == runs[0] for r in runs[1:])):
                    history.held[name] = runs[0]
                # ⚠ Per POSITION, not per output. An output that differs in
                # its status field can still write the same identifier in
                # every run, and that identifier is a thing the document got
                # right whatever the address turns out to be.
                for address in set().union(*written):
                    seen = [w.get(address, _UNSEEN) for w in written]
                    if seen[0] is not _UNSEEN and all(v == seen[0] for v in seen):
                        produced[address] = seen[0]
                    else:
                        undetermined.add(address)
            except VerifyError as exc:
                result.refusal = str(exc) if judged else f"{case.name}: {exc}"
                break
            except TypeError as exc:
                return Verification(refusal=(
                    f"output {name!r}: the document's function would not take "
                    f"the bound inputs ({exc})"))
        if result.refusal:
            verification.results.append(result)
            failed.add(id(owner))
            continue
        if wanted and not result.shown:
            # A pure computation has no holder, so what it returned is the outputs the binding
            # names, and it keeps nothing. Said as an empty `kept`, not left out: "it keeps
            # nothing" is a fact the reader should be told rather than left to infer.
            result.shown = {"inputs": dict(values), "returned": dict(shown_outputs), "kept": {}}
        # Computed either way, so what the document keeps moves on as the
        # platform's would; only the claim about this case is withheld.
        stood_in = planted.stand_in(produced, undetermined)
        if not (judged and withhold_unreceived(result, case, pack.model, hidden)):
            # ⚠ A case read as its FIRST announcement is judged on what the host publishes first,
            # which for a slot that `announces_old_off` is the old event off, not the state the
            # round ends in. The state itself is what the document kept and `history` carries on.
            read = (dict(produced, **first_announcement(pack.model, history, produced, undetermined,
                                                        slots_before))
                    if case.observed == "first" else produced)
            judge.judge(result, case, read, undetermined,
                        open_values=unknown + sorted(withheld), planted=stood_in,
                        released=unreceived_drives(case, pack.model))
        if history is not None:
            history.inputs = dict(values)
            history.published.update(produced)
            history.started = True
        # A setup step moved what it moves -- the remembered values above --
        # and nothing is claimed on it.
        if judged:
            verification.results.append(result)
    judge.attribute()
    return verification


def _default_codegen() -> pathlib.Path:
    """Where the product's generator is, by default: `SCE_CODEGEN` when the
    environment names one, else this tree's own build.

    ⚠ The environment first because an installed bundle has no tree: its
    launcher names the generator it ships beside this package
    (`scripts/package_sce_author.sh`). Resolved to an absolute path, since a
    run for a document handed over as text starts in the directory it was
    staged in, and a relative name would be read from there.
    """
    import os

    named = os.environ.get("SCE_CODEGEN")
    if named:
        return pathlib.Path(named).resolve()
    root = pathlib.Path(__file__).resolve().parents[3]
    return root / "target" / "debug" / "sce-codegen"
