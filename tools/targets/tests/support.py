"""What the targets' tests share: the made-up pack, a working copy of it, and the chain.

The fixture is synthetic on purpose. A test here never carries a platform's names, so the
tests can be read by anyone and the tools cannot have learned a platform from them.
"""

from __future__ import annotations

import atexit
import functools
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

import yaml

from sce_targets import standalone

HERE =pathlib.Path(__file__).resolve().parent
TARGETS = HERE.parent
FIXTURE = HERE / "fixtures" / "pump"
STATECHART_FIXTURE = HERE / "fixtures" / "lamp"
BEACON_FIXTURE = HERE / "fixtures" / "beacon"
LATCH_FIXTURE = HERE / "fixtures" / "latch"
GAUGE_FIXTURE = HERE / "fixtures" / "gauge"
CHIME_FIXTURE = HERE / "fixtures" / "chime"
SCHEMA = TARGETS / "schema" / "logical-interface.v1.schema.json"
STANDALONE_TARGET = TARGETS / "targets" / "standalone.yaml"


def codegen_is_built() -> bool:
    from sce_author.verify import _default_codegen
    return _default_codegen().exists()


def compiler() -> str | None:
    return shutil.which("g++") or shutil.which("c++")


REPO = TARGETS.parent.parent
# What a statechart library links beyond the machine the generator writes: the runtime sources the
# standalone target names (one list, its own), staged here into the flat directory it copies from,
# and the headers they and the machine include (tree_includes).
RUNTIME_SOURCES = tuple(REPO / source for source in standalone.RUNTIME_SOURCES)
# Where the CMake targets a machine compiles against are declared, by name.
INTERFACE_TARGETS = {
    "sce_core": REPO / "sce",
    "sce_forge_runtime": REPO / "backends" / "cpp" / "forge-runtime",
}


def tree_includes(target: str = "sce_core") -> tuple:
    """The include directories of this tree that `target`'s interface names, and those of what it links.

    A consumer links `SCE::sce_core` and is given them; a suite that runs the compiler itself reads
    the same declaration here, since a list written beside it does not hold a directory the interface
    gains. A linked target INTERFACE_TARGETS does not place is an error, never a directory left out.
    The JSON library's directory is the tree the record names (third_party_dir), so it is none of these."""
    home = INTERFACE_TARGETS.get(target)
    if home is None:
        raise AssertionError(f"sce_core's interface links {target}, whose directory INTERFACE_TARGETS "
                             "does not name")
    declared = re.sub(r"#.*", "", (home / "CMakeLists.txt").read_text(encoding="utf-8"))
    directories = [(home / below).resolve()
                   for block in re.findall(rf"target_include_directories\(\s*{target}\s([^)]*)\)", declared)
                   for below in re.findall(r"\$<BUILD_INTERFACE:\$\{CMAKE_CURRENT_SOURCE_DIR\}/([^>]+)>", block)]
    if not directories:
        raise AssertionError(f"no include directory of {target} was read from {home / 'CMakeLists.txt'}")
    for block in re.findall(rf"target_link_libraries\(\s*{target}\s+INTERFACE\s([^)]*)\)", declared):
        for linked in block.split():
            directories.extend(tree_includes(linked))
    return tuple(dict.fromkeys(directories))


@functools.lru_cache(maxsize=None)
def third_party_dir(name: str) -> pathlib.Path:
    """The tree of the upstream source `name` (docs/adr/0176), as the one module that fetches what
    third_party/dependencies.json names answers it in script mode; a test spells no path of its own."""
    cmake = shutil.which("cmake")
    if cmake is None:
        raise AssertionError(f"cmake is not on PATH, and the tree of {name} is asked of "
                             "cmake/SCEThirdParty.cmake")
    asked = subprocess.run([cmake, f"-DSCE_THIRD_PARTY={name}", "-P",
                            str(REPO / "cmake" / "SCEThirdParty.cmake")],
                           capture_output=True, text=True, cwd=REPO)
    if asked.returncode == 0:
        for line in asked.stdout.splitlines():
            named, _, path = line.partition("\t")
            if named == name and path:
                return pathlib.Path(path)
    raise AssertionError(f"cmake/SCEThirdParty.cmake gave no tree of {name} "
                         f"(exit {asked.returncode}):\n{asked.stdout}{asked.stderr}")


def runtime_includes() -> tuple:
    """The include directories the runtime sources and a statechart's machine compile against."""
    return (*tree_includes(), third_party_dir("nlohmann_json") / "single_include")


_runtime_objects: dict = {}


def runtime_to_link(lib: pathlib.Path, includes: list) -> list:
    """What a statechart library links of the runtime: the sources the generator copied beside it.

    They are the same files for every library, and compiling them is most of what building
    one costs, so a copy that is byte for byte the repository's is compiled once for the whole run
    and linked as an object. A copy that differs (the generator changed it) is compiled in place."""
    linked = []
    for copy in sorted(lib.glob("Sce*.cpp")):
        original = next(p for p in RUNTIME_SOURCES if p.name == copy.name[3:])
        if copy.read_bytes() != original.read_bytes():
            linked.append(str(copy))
            continue
        if copy.name not in _runtime_objects:
            if "directory" not in _runtime_objects:
                _runtime_objects["directory"] = pathlib.Path(tempfile.mkdtemp(prefix="sce-targets-runtime-"))
                atexit.register(shutil.rmtree, _runtime_objects["directory"], ignore_errors=True)
            obj = _runtime_objects["directory"] / (copy.stem + ".o")
            built = subprocess.run([compiler(), "-std=c++17", "-Wall", "-Wextra", "-Werror", "-c",
                                    *includes, str(copy), "-o", str(obj)],
                                   capture_output=True, text=True)
            if built.returncode != 0:
                raise AssertionError(f"the runtime source {copy.name} does not build:\n{built.stderr}")
            _runtime_objects[copy.name] = obj
        linked.append(str(_runtime_objects[copy.name]))
    return linked


class Working(unittest.TestCase):
    """A scratch copy of the pack, because the tools write beside what they read. The pack is the
    pump (a transform) unless a test names another."""

    fixture = FIXTURE
    component = "pump"

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self._tmp.name)
        self.pack = self.root / "pack"
        shutil.copytree(self.fixture, self.pack)
        self.binding = self.pack / f"{self.component}.binding.yaml"
        self.spec = self.pack / "specification.md"

    def tearDown(self):
        self._tmp.cleanup()

    def run_module(self, module: str, *args, env_extra: dict | None = None) -> subprocess.CompletedProcess:
        """A tool as a person runs it, with the authoring core on the module path."""
        env = {**os.environ, **(env_extra or {})}
        env["PYTHONPATH"] = os.pathsep.join(
            [str(TARGETS), str(TARGETS.parent / "authoring"), env.get("PYTHONPATH", "")])
        return subprocess.run([sys.executable, "-m", module, *map(str, args)],
                              capture_output=True, text=True, env=env)

    def split(self, into: pathlib.Path | None = None) -> pathlib.Path:
        out = into or self.root / "split"
        done = self.run_module("sce_targets.split", "split", self.binding, self.pack, self.spec, out)
        self.assertEqual(0, done.returncode, done.stderr)
        return out

    def built_and_replayed(self, split_dir: pathlib.Path) -> dict:
        """Build the standalone library from a split, replay the pack's examples on it, and
        say what came of it: the replay's exit code (`rc`), what each case did (`cases`, by
        name: passed or not) and the whole log."""
        from sce_author.verify import _default_codegen
        interface = split_dir / "logical" / f"{self.component}.interface.yaml"
        script = self.root / "replay.txt"
        done = self.run_module("sce_targets.replay", interface, split_dir / "profile" / f"{self.component}.yaml",
                               self.pack, script)
        self.assertEqual(0, done.returncode, done.stderr)
        lib = self.root / "lib"
        statechart = self.interface(split_dir)["kind"] == "statechart"
        env_extra = {}
        if statechart:
            staged = self.root / "runtime"
            staged.mkdir()
            for source in RUNTIME_SOURCES:
                shutil.copy2(source, staged / source.name)
            env_extra["SCE_RUNTIME_SOURCE_DIR"] = str(staged)
        done = self.run_module("sce_targets.standalone", interface, STANDALONE_TARGET,
                               _default_codegen(), lib, env_extra=env_extra)
        self.assertEqual(0, done.returncode, done.stdout + done.stderr)
        binary = self.root / "replay"
        includes = [x for p in runtime_includes() for x in ("-I", str(p))] if statechart else []
        runtime = runtime_to_link(lib, includes) if statechart else []
        built = subprocess.run([compiler(), "-std=c++17", "-Wall", "-Wextra", "-Werror",
                                "-I", str(lib), "-I", str(lib / "machine"), *includes,
                                str(lib / f"{self.component}Replay.cpp"), *runtime, "-o", str(binary)],
                               capture_output=True, text=True)
        self.assertEqual(0, built.returncode, built.stderr)
        ran = subprocess.run([str(binary), str(script)], capture_output=True, text=True)
        verdicts = {}
        for line in ran.stdout.splitlines():
            if line.startswith("PASS "):
                verdicts[line[5:]] = True
            elif line.startswith("FAIL "):
                verdicts[line[5:].split(" --")[0]] = False
        return {"rc": ran.returncode, "cases": verdicts, "log": ran.stdout}

    def interface(self, split_dir: pathlib.Path) -> dict:
        return yaml.safe_load((split_dir / "logical" / f"{self.component}.interface.yaml")
                              .read_text(encoding="utf-8"))

    def schema(self) -> dict:
        return json.loads(SCHEMA.read_text(encoding="utf-8"))
