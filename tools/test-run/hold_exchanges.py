#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Holds the programs of a backend's generated test suites to the exchanges of a
test manager (docs/adr/0247).

It starts each program as a test manager starts one and compares what it says with
the exchanges written by hand under sce-build/tests/fixtures/test_run_exchanges/,
which sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs
describes and holds to the wire schemas and to one another. One driver holds every
backend, so what is asked of a program is written once, and the test of a backend
says which programs it built:

    hold_exchanges.py --backend rust --program runtime_suite=<path> ...
                      --scripted <path> [--generator <digest>] [--owed <item>] ...

--program    the suite's own program, which has no system adapter.
--scripted   the program whose system adapter does what the variable
             SCE_SCRIPTED_ADAPTER names: what an exchange says of its adapter, or
             what one of the live scripts below does. The Rust one says what each
             of them is, backends/rust/suite-runners/src/bin/scripted_adapter_runner.rs.
--generator  the digest `hello` has to name, where the test knows it.
--owed       an item the backend does not hold yet. It is listed and not run. A name
             that is no item is refused, so none outlives what it was owed for.

The items are the exchanges a suite writes, by their names, and the live checks: who
a program says it is, and what an adapter of a real link and a process of its own does
to a run. A line is printed for each, and the exit status is 0 where every one is held
or owed, 1 where one is not, and 2 where the command line cannot be followed.

What a program writes is what the exchange holds, line for line, but for what is of the
program and of the day: `backend`, `generator` and `suite.source_hash` of `hello`, which
are held apart, `utc_us` of `started`, and each `detail`, which is prose. Each line is in
the one text of its frame, the JSON Canonicalization Scheme.

On a system that is no POSIX one a program refuses a test manager (docs/adr/0247, D11),
so there is nothing to hold it to.
"""

from __future__ import annotations

import argparse
import json
import os
import queue
import re
import subprocess
import sys
import threading
from pathlib import Path
from typing import Any, Callable, Iterable, Optional

EXCHANGES = Path(__file__).resolve().parents[2] / "sce-build/tests/fixtures/test_run_exchanges"

# How long a program has for its next line, and to end, before it is said to hang.
AT_MOST_S = 60.0

SCRIPT = "SCE_SCRIPTED_ADAPTER"

# The first argument of this program as the manager that is killed (is_killed_with).
AS_MANAGER = "--as-the-manager-that-is-killed"

# The request to run `answers_the_job` with no value given.
RUN = ('{"parameters":{},"protocol":"sce-test-run.v1","request":"run",'
       '"test_case":"answers_the_job","world":[]}')

# What of a frame is of the program and of the day.
ITS_OWN = [("backend",), ("generator",), ("suite", "source_hash"), ("utc_us",), ("detail",),
           ("error", "detail"), ("failure", "detail")]


class NotHeld(Exception):
    """A program did not do what is asked of it. Its text is why."""


def holds(condition: bool, why: str) -> None:
    if not condition:
        raise NotHeld(why)


# -- A frame and its one text ------------------------------------------------


def object_of(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    members = dict(pairs)
    holds(len(members) == len(pairs), "an object names a member twice")
    return members


def no_number(text: str) -> Any:
    raise NotHeld(f"a frame holds the number {text}, and an integer is the text of its digits")


def read_frame(line: str) -> dict[str, Any]:
    """The frame of `line`, a line of the output with its line feed."""
    holds(line.endswith("\n"), f"a frame is a line: {line!r}")
    try:
        frame = json.loads(line, object_pairs_hook=object_of, parse_int=no_number,
                           parse_float=no_number, parse_constant=no_number)
    except json.JSONDecodeError as refused:
        raise NotHeld(f"a line is no JSON, {refused}: {line!r}") from refused
    holds(isinstance(frame, dict), f"a frame is an object: {line!r}")
    return frame


def in_order(value: Any) -> Any:
    """`value` with the members of each object in the order of RFC 8785, that of the
    UTF-16 code units of their names."""
    if isinstance(value, dict):
        names = sorted(value, key=lambda name: name.encode("utf-16-be", "surrogatepass"))
        return {name: in_order(value[name]) for name in names}
    if isinstance(value, list):
        return [in_order(item) for item in value]
    return value


def one_text(frame: dict[str, Any]) -> str:
    """The one text of `frame`, which holds no number."""
    return json.dumps(in_order(frame), ensure_ascii=False, separators=(",", ":"))


def common(line: str) -> dict[str, Any]:
    """The frame of `line` without what is of the program and of the day."""
    frame = read_frame(line)
    for path in ITS_OWN:
        within: Any = frame
        for member in path[:-1]:
            within = within.get(member) if isinstance(within, dict) else None
        if isinstance(within, dict) and path[-1] in within:
            within[path[-1]] = ""
    for refusal in frame.get("refusals", []):
        refusal["detail"] = ""
    return frame


# -- A program a manager has started -----------------------------------------


class Started:
    """A process, its input until the manager closes it, and what it writes, read by
    threads so that a program that hangs is told from one that is slow to be read."""

    def __init__(self, command: list[str], script: Optional[str] = None) -> None:
        env = dict(os.environ)
        env.pop(SCRIPT, None)
        if script is not None:
            env[SCRIPT] = script
        try:
            self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            stderr=subprocess.PIPE, env=env)
        except OSError as refused:
            raise NotHeld(f"{command[0]} does not start: {refused}") from refused
        self._lines: queue.Queue[Optional[bytes]] = queue.Queue()
        self._errors: queue.Queue[bytes] = queue.Queue()
        threading.Thread(target=self._read_lines, daemon=True).start()
        threading.Thread(target=self._read_errors, daemon=True).start()

    def _read_lines(self) -> None:
        for line in self.process.stdout:
            self._lines.put(line)
        self._lines.put(None)

    def _read_errors(self) -> None:
        self._errors.put(self.process.stderr.read())

    def __enter__(self) -> "Started":
        return self

    def __exit__(self, *_: object) -> None:
        # Of a program that was held to all it was asked this finds nothing to end.
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()
        self.close_input()

    def line(self) -> Optional[str]:
        """The next line of the output, or none at its end."""
        try:
            line = self._lines.get(timeout=AT_MOST_S)
        except queue.Empty:
            raise NotHeld("the program writes nothing more, and does not end") from None
        if line is None:
            return None
        try:
            return line.decode("utf-8")
        except UnicodeDecodeError as refused:
            raise NotHeld(f"a line is no UTF-8: {line!r}") from refused

    def lines(self) -> list[str]:
        read = []
        while (line := self.line()) is not None:
            read.append(line)
        return read

    def write(self, line: str) -> None:
        try:
            self.process.stdin.write(line.encode("utf-8") + b"\n")
            self.process.stdin.flush()
        except OSError as refused:
            raise NotHeld(f"the program does not read its input: {refused}") from refused

    def close_input(self) -> None:
        try:
            self.process.stdin.close()
        except OSError:
            # What a line it did not read leaves; the program has ended.
            pass

    def ended(self) -> tuple[int, str]:
        """How it ended, once it has closed its output, and what it wrote to its
        standard error: the two outputs have no writer left, so it is at its end."""
        try:
            complaints = self._errors.get(timeout=AT_MOST_S)
            status = self.process.wait(timeout=AT_MOST_S)
        except (queue.Empty, subprocess.TimeoutExpired):
            raise NotHeld("the program does not end") from None
        return status, complaints.decode("utf-8", "replace")


# -- What is held ------------------------------------------------------------


class Exchange:
    """An exchange, as its three files hold it."""

    def __init__(self, directory: Path) -> None:
        self.name = directory.name
        self.index = json.loads((directory / "exchange.json").read_text(encoding="utf-8"))
        self.stdin = (directory / "stdin.jsonl").read_text(encoding="utf-8").splitlines()
        self.stdout = (directory / "stdout.jsonl").read_text(encoding="utf-8").splitlines(keepends=True)
        if len(self.index["stdin_after"]) != len(self.stdin):
            raise ValueError(f"{self.name}: `stdin_after` says when each line is written")

    def is_of_a_suite(self) -> bool:
        """Whether a suite's program writes it, and no stand-in for one."""
        writer = self.index["writer"]
        if writer not in ("suite", "stand-in"):
            raise ValueError(f"{self.name}: '{writer}' is no writer of an exchange")
        return writer == "suite"

    def held_with(self, program: Started) -> list[str]:
        """The manager's part of it: what it writes, when it closes its end, and the
        lines it reads."""
        read: list[str] = []
        while True:
            for after, line in zip(self.index["stdin_after"], self.stdin):
                if after == len(read):
                    program.write(line)
            if self.index["input_ends_after"] == len(read):
                program.close_input()
            line = program.line()
            if line is None:
                return read
            read.append(line)


class Backend:
    """The programs of a backend, and what each is held to."""

    def __init__(self, name: str, generator: Optional[str], programs: dict[str, str],
                 scripted: Optional[str]) -> None:
        self.name = name
        self.generator = generator
        self.programs = programs
        self.scripted = scripted

    def program_of(self, suite: str) -> Started:
        """The program of `suite`, which has no system adapter, for one exchange."""
        holds(suite in self.programs, f"no program of the suite {suite} is given")
        return Started([self.programs[suite], "--managed"])

    def with_adapter(self, script: str) -> Started:
        """The program whose system adapter does what `script` says."""
        return Started([self.adapter_program(), "--managed"], script)

    def adapter_program(self) -> str:
        holds(self.scripted is not None, "no program with a system adapter is given")
        return self.scripted

    def is_said(self, hello: dict[str, Any]) -> str:
        """Holds `hello` to who the program is; the digest of its suite's documents."""
        holds(hello.get("kind") == "hello", f"a program speaks first: {hello}")
        holds(hello.get("backend") == self.name, f"the program is of {self.name}: {hello}")
        source_hash = hello["suite"].get("source_hash")
        for digest in (hello.get("generator"), source_hash):
            holds(isinstance(digest, str) and re.fullmatch("[0-9a-f]{64}", digest) is not None,
                  f"'{digest}' is no digest: {hello}")
        if self.generator is not None:
            holds(hello["generator"] == self.generator,
                  f"the program names the sources {self.generator}: {hello}")
        return source_hash

    def says(self, exchange: Exchange) -> None:
        """What the program says is what `exchange` holds."""
        program = (self.program_of(exchange.index["suite"]) if exchange.index["adapter"] == "none"
                   else self.with_adapter(exchange.name))
        with program:
            lines = exchange.held_with(program)
            status, complaints = program.ended()
        for line in lines:
            text = one_text(read_frame(line))
            holds(line == text + "\n", f"a frame is written in its one text\n  {line!r}\n  {text!r}")
        # As text, so that a truth value is not taken for a number that equals it.
        said = [one_text(common(line)) for line in lines]
        wanted = [one_text(common(line)) for line in exchange.stdout]
        for at in range(max(len(said), len(wanted))):
            is_said = said[at] if at < len(said) else "nothing"
            is_wanted = wanted[at] if at < len(wanted) else "nothing"
            holds(is_said == is_wanted, f"frame {at + 1} differs\n  said   {is_said}\n  wanted {is_wanted}\n"
                                        f"{complaints}")
        holds(status == exchange.index["exit"]["status"], f"it ended with {status}: {complaints}")
        self.is_said(read_frame(lines[0]))

    def ran(self, script: str) -> tuple[list[dict[str, Any]], str]:
        """The frames after `hello` of a run of `answers_the_job` whose adapter does what
        `script` says, all of them read, and what the program wrote to its standard
        error. Its input stays open until it has ended."""
        with self.with_adapter(script) as program:
            program.write(RUN)
            frames = [read_frame(line) for line in program.lines()]
            status, complaints = program.ended()
        holds(status == 0, f"it ended with {status}: {complaints}")
        holds(len(frames) >= 2, f"a run has a first frame and a last: {frames}")
        self.is_said(frames[0])
        holds(frames[-1].get("kind") == "end", f"the last frame says how it ended: {frames[-1]}")
        return frames[1:], complaints


def crossings(frames: Iterable[dict[str, Any]], direction: str) -> list[str]:
    """The instant of each message that crossed, by the way it went."""
    return [frame["crossing"]["at"] for frame in frames if frame.get("direction") == direction]


def ends(frames: list[dict[str, Any]], complaints: str, **members: str) -> dict[str, Any]:
    """The last frame, which holds `members`."""
    end = frames[-1]
    for member, wanted in members.items():
        holds(end.get(member) == wanted, f"its {member} is {wanted}: {end}\n{complaints}")
    return end


def says_who_it_is(backend: Backend) -> None:
    """The first frame says who the program is: the runtime it links, by the digest of
    its sources, and the documents of its suite, by the digest the generator bound its
    unit with. A manager that asks nothing closes its end, and has no exchange."""
    holds(len(backend.programs) >= 2, "two programs are asked who they are")
    hashes: dict[str, str] = {}
    for suite in backend.programs:
        with backend.program_of(suite) as program:
            hello = read_frame(program.line() or "")
            hashes[suite] = backend.is_said(hello)
            holds(hello["protocols"] == ["sce-test-run.v1"], f"it speaks one protocol: {hello}")
            holds(hello["suite"]["name"] == suite, f"it is the program of {suite}: {hello}")
            program.close_input()
            holds(program.line() is None, "nothing follows where nothing was asked")
            status, complaints = program.ended()
        holds(status == 2, f"it ended with {status}: {complaints}")
        holds(complaints != "", "a person is told why")
    holds(len(set(hashes.values())) == len(hashes), f"two suites are two sets of documents: {hashes}")


def prints_and_starts_a_child(backend: Backend) -> None:
    """D11: what an adapter prints, or a process it starts, reaches the standard error
    and leaves the stream of the frames whole; and whichever of them reads the standard
    input finds its end, and does not wait for a stop that is not for it."""
    frames, complaints = backend.ran("prints_and_starts_a_child")
    end = ends(frames, complaints, verdict="pass")
    for member, kind in (("records", "record"), ("crossings", "crossing")):
        count = sum(frame["kind"] == kind for frame in frames)
        holds(end[member] == str(count), f"it counts {count} {member}: {end}")
    for printed in ("the adapter prints", "the adapter read 0 bytes", "a child prints",
                    "a child read to the end"):
        holds(printed in complaints, f"'{printed}' is on the standard error: {complaints}")


def hears_an_answer_on_a_thread(backend: Backend) -> None:
    """D10: an input that arrives on the machine's clock while a timer runs is taken at
    the instant it arrived at, and not when the timer expires."""
    frames, complaints = backend.ran("hears_an_answer_on_a_thread")
    ends(frames, complaints, verdict="pass")
    taken = crossings(frames, "input")
    holds(len(taken) == 1, f"one answer is taken: {taken}")
    holds(f"arrived at {taken[0]}\n" in complaints, f"taken at {taken[0]}: {complaints}")
    # The answer took 30 ms, and the timer that ran is of a second.
    holds(30_000 <= int(taken[0]) < 1_000_000, f"taken at {taken[0]}")


def keeps_its_verdict(script: str) -> Callable[[Backend], None]:
    def held(backend: Backend) -> None:
        """D6: what the system under test does to a link is its behaviour. A message to
        a peer that refuses the link in the middle of a run, or that has closed it, has
        crossed, and the test case has the verdict it comes to with no answer."""
        frames, complaints = backend.ran(script)
        ends(frames, complaints, verdict="fail")
        holds(crossings(frames, "output") == ["0"], f"the message crossed: {frames}")
        holds(crossings(frames, "input") == [], f"nothing answered: {frames}")
        holds("the peer took nothing" in complaints, f"it met the end of its peer: {complaints}")

    return held


def is_refused_before_the_test_case(backend: Backend) -> None:
    """D6: a link that is refused before the test case has started is the test bed's:
    there is no test case yet that could judge it."""
    frames, complaints = backend.ran("is_refused_before_the_test_case")
    holds(len(frames) == 1, f"nothing of the test case is said: {frames}")
    failure = ends(frames, complaints, outcome="failed")["failure"]
    holds(failure["class"] == "test-link-unavailable", f"it is the test link's: {failure}")
    holds(failure.get("system_port") == "sut", f"it is of the system port: {failure}")


def outlives_its_manager(backend: Backend) -> None:
    """D5: a manager that is killed has asked for nothing, and the run it started ends
    all the same. The adapter of this one leaves its wait by the stop of its run alone."""
    command = [sys.executable, str(Path(__file__).resolve()), AS_MANAGER, backend.adapter_program(), RUN]
    with Started(command, "outlives_its_manager") as manager:
        while True:
            line = manager.line()
            holds(line is not None, "the run waits and does not end")
            # The last record before the run waits.
            if read_frame(line).get("record", {}).get("kind") == "timer-started":
                break
        manager.process.kill()
        # The program has the manager's standard error for its own, so this is the end
        # of both.
        status, complaints = manager.ended()
    holds(status != 0, f"the manager was killed: {complaints}")


def is_killed_with(program: str, request: str) -> None:
    """A test manager that starts `program`, writes `request` and prints each line it
    reads, until it is killed (outlives_its_manager)."""
    with subprocess.Popen([program, "--managed"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        process.stdin.write(request.encode("utf-8") + b"\n")
        process.stdin.flush()
        for line in process.stdout:
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()


LIVE: dict[str, Callable[[Backend], None]] = {
    "says_who_it_is": says_who_it_is,
    "prints_and_starts_a_child": prints_and_starts_a_child,
    "hears_an_answer_on_a_thread": hears_an_answer_on_a_thread,
    "is_refused_in_the_middle_of_a_run": keeps_its_verdict("is_refused_in_the_middle_of_a_run"),
    "sends_to_a_link_its_peer_has_closed": keeps_its_verdict("sends_to_a_link_its_peer_has_closed"),
    "is_refused_before_the_test_case": is_refused_before_the_test_case,
    "outlives_its_manager": outlives_its_manager,
}


def items() -> dict[str, Callable[[Backend], None]]:
    """Everything a backend is held to, by name."""
    held: dict[str, Callable[[Backend], None]] = {}
    for directory in sorted(EXCHANGES.iterdir()):
        exchange = Exchange(directory)
        if exchange.is_of_a_suite():
            held[exchange.name] = lambda backend, exchange=exchange: backend.says(exchange)
    if not held or held.keys() & LIVE.keys():
        raise ValueError(f"{EXCHANGES} holds exchanges, and none has the name of a live check")
    return {**held, **LIVE}


def main(args: list[str]) -> int:
    if args[:1] == [AS_MANAGER]:
        is_killed_with(*args[1:])
        return 0
    parser = argparse.ArgumentParser(description="Holds the programs of a backend's test suites to the "
                                                 "exchanges of a test manager (docs/adr/0247).")
    parser.add_argument("--backend", required=True, help="the backend `hello` names")
    parser.add_argument("--generator", help="the digest of the runtime's sources `hello` names")
    parser.add_argument("--program", action="append", default=[], metavar="SUITE=PATH",
                        help="the program of a suite, with no system adapter")
    parser.add_argument("--scripted", metavar="PATH", help="the program whose adapter does what a script says")
    parser.add_argument("--owed", action="append", default=[], metavar="ITEM",
                        help="an item the backend does not hold yet")
    asked = parser.parse_args(args)
    programs: dict[str, str] = {}
    for given in asked.program:
        suite, equals, path = given.partition("=")
        if not equals or not suite or not path or suite in programs:
            parser.error(f"--program {given}: a suite, once, and the path of its program")
        programs[suite] = path
    every = items()
    if unknown := sorted(set(asked.owed) - every.keys()):
        parser.error(f"--owed {', '.join(unknown)}: nothing of the name is held")

    backend = Backend(asked.backend, asked.generator, programs, asked.scripted)
    held, failed = 0, 0
    for name, hold in every.items():
        if name in asked.owed:
            print(f"owed    {name}")
            continue
        try:
            hold(backend)
        except NotHeld as why:
            failed += 1
            print(f"FAILED  {name}: {why}")
        else:
            held += 1
            print(f"held    {name}")
        sys.stdout.flush()
    print(f"{held} held, {failed} failed, {len(every) - held - failed} owed")
    return 0 if failed == 0 and held > 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
