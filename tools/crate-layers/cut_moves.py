# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Where the files of a cut go, and what each path that names one of them becomes.

A cut moves whole files between directories, and main moves under it while it is written, so what it does is computed
from the tree at hand and never kept as a list. The map of the crate (`layers.toml` for the core) says where a layer's
package stands and where its sources stand in it (`package`, `at`, `sources`); each file keeps the place it has under
the source directory of the crate. Layers of one place leave as one crate.

Rewritten, in every tracked file of text, is a path that names a file that moves, or a directory all of whose files
move to one place and any name in it, in each of the forms the repository writes one:

  - from the root of the repository, whatever stands before it (`crate/src/high/mod.rs`);
  - from the package's directory, inside that package (`src/high/mod.rs`);
  - as a label of Bazel (`//crate:src/high/mod.rs`), whose package is the one that holds the file after the cut;
  - from the file that includes it (`include_str!("../x.json")`, `#[path = "x.rs"]`), where either of the two moves.

Listed for a person, who alone can say what is meant, is a directory that keeps some of its files and loses others (a
glob of a workflow, the root of a walk), a `.join("src")`, which names no directory by itself, the root of the crate
said from its package (`src/lib.rs`, which every package has one of), the bindings of the ledgers, which move by their
own primitives, and the module lines that leave their parent. What a decision record
under `docs/adr` names is what stood there on its day, so it is counted and left.
"""

import io
import os
import re
import tempfile
from collections import Counter, defaultdict

from rust_modules import words_of

INCLUDED = re.compile(r'(\binclude(?:_str|_bytes)?!\s*\(\s*"|#\[path\s*=\s*")([^"\n]+)(?=")')
JOINED = re.compile(r'\.join\("src/?"\)')
LEDGER = "/.atomic/"
RECORDS = "docs/adr/"


class Moves:
    """The files of the crates `out_of`, each with its place after the cut.

    `tracked` is every path of the tree from its root, and `read(path)` its text, or None where it holds none."""

    def __init__(self, crate, layers, out_of, tracked, read):
        self.read, self.tracked, self.held = read, sorted(tracked), set(tracked)
        self.out_of = out_of
        self.src = os.path.dirname(layers.root)
        self.package = os.path.dirname(self.src)
        self.crate, self.layers = crate, layers
        missing = [name for name in sorted(out_of) if name not in layers.placed]
        if missing:
            raise ValueError(f"layers.toml says no place for {', '.join(missing)}: write its `package`, `at` and "
                             "`sources`")
        module_of = {}
        for source in crate.sources:
            module_of[source.path] = layers.of(min(source.modules, key=len))
        self.to, self.into, self.parts = {}, {}, {}
        held = defaultdict(Counter)
        for path in self.tracked:
            if not path.startswith(self.src + "/"):
                continue
            name = module_of.get(path) or self.beside(path)
            self.parts[path] = name if name in out_of else None
            under = os.path.dirname(path)
            while under.startswith(self.src):
                held[under][self.parts[path]] += 1
                under = os.path.dirname(under)
            if name in out_of:
                self.to[path] = self.place(name, path)
                self.into[path] = name
        self.whole, self.losing = {}, {}
        for path, parts in held.items():
            names = [name for name in parts if name is not None]
            if len(names) == len(parts) and len({self.layers.placed[name] for name in names}) == 1:
                self.whole[path] = self.place(names[0], path)
                self.into[path] = names[0]
            elif names:
                self.losing[path] = (sum(parts[name] for name in names), sum(parts.values()))

    def place(self, name, path):
        _, at, sources = self.layers.placed[name]
        return f"{at}/{sources}/{path[len(self.src) + 1:]}"

    def beside(self, path):
        """The crate of a file no module is written in: the one its directory's module goes to, unless an entry of
        `files` names it or a directory above it."""
        parts = path[len(self.src) + 1:].split("/")
        for length in range(len(parts), 0, -1):
            if "/".join(parts[:length]) in self.layers.files:
                return self.layers.files["/".join(parts[:length])]
        for length in range(len(parts) - 1, 0, -1):
            if tuple(parts[:length]) in self.crate.modules:
                return self.layers.of(tuple(parts[:length]))
        return None

    def new(self, path):
        """(the place after the cut, the crate) of a file that moves, or of any name in a directory that moves whole:
        a test that asks of a file that is not there asks it of the same place."""
        if path in self.to:
            return self.to[path], self.into[path]
        above = path
        while above.startswith(self.src):
            if above in self.whole:
                return self.whole[above] + path[len(above):], self.into[above]
            above = os.path.dirname(above)
        return None, None

    def rewritten(self, path, text):
        """(the text after the cut, [(line, what stood there, what stands there)], [(line, what a person reads)])."""
        done, left = [], []

        def line(at):
            return text.count("\n", 0, at) + 1

        def included(match):
            named = match.group(2)
            target = os.path.normpath(os.path.join(os.path.dirname(path), named))
            at = os.path.dirname(self.to.get(path, path))
            now = os.path.relpath(self.to.get(target, target), at)
            if target not in self.held or path not in self.to and target not in self.to or now == named:
                return match.group(0)
            done.append((line(match.start()), named, now))
            return match.group(1) + now

        def stem(match):
            # A sentence that ends with the path, and a glob of all that is under it, are no part of its name.
            whole = match.group("path").rstrip("./")
            return whole, match.group("path")[len(whole):] + match.group("glob")

        def named(match):
            whole, rest = stem(match)
            now, _ = self.new(self.src + whole)
            if now is not None:
                done.append((line(match.start()), self.src + whole + rest, now + rest))
                return now + rest
            if self.src + whole in self.losing:
                left.append((line(match.start()), self.src + whole + rest))
            return match.group(0)

        def labelled(match):
            whole, rest = stem(match)
            now, crate = self.new(self.src + whole)
            if now is None:
                return match.group(0)
            _, at, _ = self.layers.placed[crate]
            said = f"//{at}:{now[len(at) + 1:]}{rest}"
            done.append((line(match.start()), match.group(0), said))
            return said

        def of_package(match):
            whole, rest = stem(match)
            now = self.to.get(self.src + whole)
            if now is None:
                return match.group(0)
            if self.src + whole == self.layers.root:
                left.append((line(match.start()), match.group(0)))
                return match.group(0)
            said = now[len(self.package) + 1:] + rest
            done.append((line(match.start()), match.group(0), said))
            return said

        under = r"(?P<path>(?:/[\w.-]+)*/?)(?P<glob>\**)"
        inner, given = re.escape(os.path.basename(self.src)), text
        # A form that keeps its line count is read in the text the form before it left.
        if path.endswith(".rs") and (path in self.to or path.startswith(self.package + "/")):
            text = INCLUDED.sub(included, text)
        if f"//{self.package}:{os.path.basename(self.src)}/" in text:
            text = re.sub(rf"//{re.escape(self.package)}:{inner}(?=/){under}", labelled, text)
        if self.src in text:
            text = re.sub(rf"(?<![\w.-]){re.escape(self.src)}(?![\w-]){under}", named, text)
        if path.startswith(self.package + "/"):
            text = re.sub(rf"(?<![\w./:-]){inner}(?=/){under}", of_package, text)
            if path.endswith(".rs"):
                left += [(line(match.start()), match.group(0)) for match in JOINED.finditer(text)]
        assert given.count("\n") == text.count("\n")
        return text, sorted(done), sorted(left)

    def plan(self):
        """What the cut does to the tree, as (path, new path, new text or None where it stays, done, left)."""
        for path in self.tracked:
            text = None if LEDGER in path or path.startswith(RECORDS) else self.read(path)
            after, done, left = (None, [], []) if text is None else self.rewritten(path, text)
            if path in self.to or done or left:
                yield path, self.to.get(path, path), after if done else None, done, left

    def named_in(self, within):
        """{file that moves: how often the files `within` name it}, for what is not rewritten."""
        named = defaultdict(Counter)
        form = re.compile(rf"(?<![\w.-]){re.escape(self.src)}((?:/[\w.-]+)+)")
        for path in self.tracked:
            if within in path:
                for match in form.finditer(self.read(path) or ""):
                    whole = self.src + match.group(1).rstrip(".")
                    if self.new(whole)[0] is not None:
                        named[path][whole] += 1
        return named

    def leaving(self):
        """(the file and line, the name) of each module line that leaves its parent, and of each item the map places
        apart from the file it stands in."""
        by_module = {path: source for source in self.crate.sources for path in source.modules}
        for path in sorted(set(self.crate.modules) | set(self.layers.place)):
            if not path or self.layers.of(path[:-1], path[-1]) not in self.out_of:
                continue
            parent = by_module[path[:-1]]
            own = by_module[path].path if path in by_module else None
            if self.into.get(own) != self.into.get(parent.path) or own is None:
                at = self.crate.modules[path[:-1]].at.get(path[-1])
                if at is not None and self.into.get(parent.path) not in self.out_of:
                    yield f"{parent.path}:{parent.line(at)}", "::".join(path)

    def linked(self, dependencies):
        """{the crate, None for the rest: what its files ask of a manifest and of a build script}."""
        asked = defaultdict(lambda: {"links": set(), "links in tests": set(), "features": set(), "reads": set(),
                                     "of the build": set()})
        names = {name.replace("-", "_"): name for name in dependencies}
        # A file of the tree is compiled in by its path in a literal, a macro's argument among them, and the witness
        # names each one the build script copies, so its list tells such a literal from any other path.
        literal, witness = re.compile(r'"([\w.-]+/[\w./-]+)"'), f"{self.src}/generator_witness.rs"
        copied = set(literal.findall(self.read(witness) or "")) & self.held
        for source in self.crate.sources:
            part = asked[self.into.get(source.path)]
            for reference in source.references:
                path = reference.path[1:] if reference.path[0] == "::" else reference.path
                if path and path[0] in names and self.crate.resolve(reference.module, reference.path) is None:
                    part["links in tests" if reference.test else "links"].add(names[path[0]])
            text = self.read(source.path) or ""
            part["links"] |= named_in_attributes(text, names)
            code = "\n".join(l for l in text.split("\n") if not l.lstrip().startswith("//"))
            part["features"] |= set(re.findall(r'cfg(?:_attr)?\([^\n]*?feature = "([\w-]+)"', code))
            if source.path != witness:
                part["reads"] |= copied & set(literal.findall(code))
            part["of the build"] |= set(re.findall(r'\benv!\("([A-Z_]+)"\)', code))
        for part in asked.values():
            part["links in tests"] -= part["links"]
        return asked

    def linked_by_tests(self, dependencies):
        """The crates the package's own tests and examples name: they stay with it and link by its manifest alone, so
        one it linked for a file that has moved is a development dependency then."""
        names, found = {name.replace("-", "_"): name for name in dependencies}, set()
        for path in self.tracked:
            if not path.startswith(self.package + "/") or path.startswith(self.src + "/") or not path.endswith(".rs"):
                continue
            text = self.read(path) or ""
            left = {name for name in names if names[name] not in found and re.search(rf"\b{name}\s*::", text)}
            if left:
                words = words_of(text)
                found |= {names[word] for before, word, after in zip(["", *words], words, words[1:])
                          if word in left and after == "::" and before not in ("::", ".")}
        return found


def named_in_attributes(text, names):
    """The crates of `names` that an attribute of `text` names by a path, as a list of derives does. The reader of the
    sources passes over an attribute, for it holds no item of the crate; a manifest has to say what one links all the
    same. A test's attribute counts as the crate's own."""
    words = words_of(text)
    found, depth = set(), 0
    for i, word in enumerate(words):
        if not depth and word == "[" and (words[i - 1] == "#" or words[i - 2:i] == ["#", "!"]):
            depth = 1
        elif depth:
            depth += {"[": 1, "]": -1}.get(word, 0)
            if word in names and words[i + 1] == "::" and words[i - 1] not in ("::", "."):
                found.add(names[word])
    return found


def show(moves, dependencies, out):
    by = Counter(moves.into[path] for path in moves.to)
    for name, count in sorted(by.items()):
        package, at, sources = moves.layers.placed[name]
        print(f"{name}: {count} files to {at}/{sources} (the package {package}, {at}/Cargo.toml)", file=out)
        for path, now in moves.to.items():
            if moves.into[path] == name:
                print(f"    {path} -> {now}", file=out)
    done, left = [], []
    for path, now, _, changed, read in moves.plan():
        done += [(path, *change) for change in changed]
        left += [(path, *line) for line in read]
    print(f"\npaths rewritten: {len(done)} in {len({path for path, *_ in done})} files", file=out)
    for path, line, before, after in done:
        print(f"    {path}:{line}: {before} -> {after}", file=out)
    walks = [each for each in left if each[2].startswith(".join")]
    roots = [each for each in left if moves.src + "/" + each[2].partition("/")[2] == moves.layers.root]
    left = [each for each in left if each not in walks and each not in roots]
    print(f"\nleft to a person, a directory that keeps some of its files: {len(left)}", file=out)
    for path, line, said in left:
        lost, all_of = moves.losing[moves.src + re.match(r"(?:/[\w.-]+)*", said[len(moves.src):]).group(0).rstrip("./")]
        print(f"    {path}:{line}: {said} loses {lost} of {all_of}", file=out)
    print("\nleft to a person, a `src` joined to a path, the generator's sources where the path is the package's "
          f"directory: {len(walks)}", file=out)
    for path, line, _ in walks:
        print(f"    {path}:{line}: {moves.read(path).split(chr(10))[line - 1].strip()}", file=out)
    print(f"\nleft to a person, a root said from the directory of its package: {len(roots)}", file=out)
    for path, line, _ in roots:
        print(f"    {path}:{line}: {moves.read(path).split(chr(10))[line - 1].strip()}", file=out)
    print("\nmodule lines and items that leave their file, for the root of the new crate", file=out)
    for where, module in moves.leaving():
        print(f"    {where}: {module}", file=out)
    for title, within in (("bindings the ledgers hold", LEDGER),
                          ("names in decision records, left as they are", RECORDS)):
        named = moves.named_in(within)
        print(f"\n{title}: {sum(sum(count.values()) for count in named.values())} in {len(named)} files", file=out)
        for path, count in sorted(named.items()) if within == LEDGER else ():
            for whole, times in sorted(count.items()):
                print(f"    {path}: {whole} ({times})", file=out)
    print("\nwhat each side asks of its manifest and its build script", file=out)
    for name, part in sorted(moves.linked(dependencies).items(), key=lambda each: each[0] or ""):
        print(f"    {name or 'the rest'}", file=out)
        for what, of in part.items():
            print(f"        {what}: {', '.join(sorted(of)) or 'nothing'}", file=out)
    print(f"    the tests and examples of the package\n        links: "
          f"{', '.join(sorted(moves.linked_by_tests(dependencies)))}", file=out)


def apply(moves, at):
    """Make the moves and the rewrites in the tree at `at`: another copy of the tree the moves were read from."""
    planned = list(moves.plan())
    for path, now, text, _, _ in planned:
        if now != path:
            os.makedirs(os.path.dirname(os.path.join(at, now)), exist_ok=True)
            os.rename(os.path.join(at, path), os.path.join(at, now))
        if text is not None:
            with open(os.path.join(at, now), "w", encoding="utf-8") as file:
                file.write(text)
    return len(moves.to), sum(text is not None for _, _, text, _, _ in planned)


CASE = {
    "p/src/lib.rs": "pub mod low;\npub mod high;\npub const STAMP: &str = env!(\"STAMP\");\n",
    "p/src/low.rs": "// See src/high/mod.rs and p/src/high/deep.rs.\n"
                    "const A: &str = include_str!(\"../../data/a.json\");\n"
                    "fn walk(p: &Path) { p.join(\"src\"); }\n",
    "p/src/high/mod.rs": "mod deep;\n#[path = \"../../tests/shared.rs\"]\nmod shared;\n"
                         "const A: &str = include_str!(\n    \"../../../data/a.json\"\n);\n"
                         "const B: &str = include_str!(\"words.txt\");\n"
                         "const C: &str = r#\"include_str!(\"../gone.txt\")\"#;\n"
                         "#[cfg(feature = \"wide\")]\nfn f() -> far_off::T { checkout_file!(\"data/a.json\") }\n"
                         "#[cfg(test)]\nmod tests { fn t() { only_tested::run() } }\n",
    "p/src/high/deep.rs": "#[derive(Debug, only_derived::Error)]\n#[own(crate::not_linked::Rule)]\nstruct Deep;\n",
    "p/src/high/words.txt": "words",
    "p/src/bin/tool.rs": "fn main() {}\n",
    "p/src/generator_witness.rs": "\"data/a.json\"",
    "p/tests/shared.rs": "",
    "p/tests/t.rs": "const W: &str = include_str!(\"../src/high/words.txt\");\n"
                    "const N: &[&str] = &[\"src/high/deep.rs\", \"other/src/high/deep.rs\", \"p/src\"];\n"
                    "// far_off::T is prose.\nfn t() { only_tested::run(); crate::far_off::own() }\n",
    "data/a.json": "{}",
    "list.toml": "p/src/**\np/src/high/**\n//p:src/high/words.txt\n//p:src/bin/tool.rs\n$ROOT/p/src/high/mod.rs:12\n"
                 "p/src/high/mod.rs.orig p/src/higher.rs xp/src/high/mod.rs p/srcs/high\n",
    "docs/adr/1.md": "p/src/high/mod.rs",
    "l/.atomic/w.json": "p/src/high/mod.rs p/src/low.rs p/src/high/mod.rs",
}
CASE_ROOT = "const N: &[&str] = &[\"src/lib.rs\", \"p/src/lib.rs\", \"q/src/lib.rs\"];\n"
CASE_LAYERS = """
root = "p/src/lib.rs"
[[crate]]
name = "low"
step = 1
modules = ["crate", "low"]
[[crate]]
name = "high"
step = 2
package = "p-high"
at = "p/crates/high"
sources = "src"
modules = ["high"]
[[crate]]
name = "top"
step = 3
package = "p"
at = "p"
sources = "crates/facade"
files = ["bin"]
modules = ["STAMP"]
"""
CASE_DEEP = """
[[crate]]
name = "deep"
step = 4
package = "p-high"
at = "AT"
sources = "src"
modules = ["high::deep"]
"""
CASE_AFTER = {
    # The file stays, and what it includes stays; the package's form and the root's are both read.
    "p/src/low.rs": CASE["p/src/low.rs"].replace("src/high/mod.rs", "crates/high/src/high/mod.rs")
                                        .replace("p/src/high/deep.rs", "p/crates/high/src/high/deep.rs"),
    # Two directories deeper: what stays behind is two steps further, what moves along is where it was, and a text that
    # only reads like an include of a file is left.
    "p/crates/high/src/high/mod.rs": CASE["p/src/high/mod.rs"].replace("../../../data", "../../../../../data")
                                                              .replace("../../tests", "../../../../tests"),
    "p/crates/facade/bin/tool.rs": CASE["p/src/bin/tool.rs"],
    "p/tests/t.rs": CASE["p/tests/t.rs"].replace("../src/high", "../crates/high/src/high")
                                        .replace("\"src/high", "\"crates/high/src/high"),
    # A label is of the package that holds the file. A name in a directory that moves whole moves, file or not, and one
    # that only begins or ends like the path is another's.
    "list.toml": "p/src/**\np/crates/high/src/high/**\n//p/crates/high:src/high/words.txt\n"
                 "//p:crates/facade/bin/tool.rs\n$ROOT/p/crates/high/src/high/mod.rs:12\n"
                 "p/crates/high/src/high/mod.rs.orig p/src/higher.rs xp/src/high/mod.rs p/srcs/high\n",
    "docs/adr/1.md": CASE["docs/adr/1.md"],
    "l/.atomic/w.json": CASE["l/.atomic/w.json"],
}


def self_test(crate_of, layers_of):
    """The cases above, planned in one tree and made in a copy of it."""
    was = os.getcwd()
    with tempfile.TemporaryDirectory() as here, tempfile.TemporaryDirectory() as there:
        for tree in (here, there):
            for name, text in CASE.items():
                path = os.path.join(tree, name)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w", encoding="utf-8") as file:
                    file.write(text)
        os.chdir(here)
        try:
            layers = layers_of(CASE_LAYERS)
            moves = Moves(crate_of(layers.root), layers, {"high", "top"}, list(CASE), CASE.get)
            assert set(moves.to) == {"p/src/high/mod.rs", "p/src/high/deep.rs", "p/src/high/words.txt",
                                     "p/src/bin/tool.rs"}, moves.to
            left = {(path, *line) for path, _, _, _, read in moves.plan() for line in read}
            assert left == {("list.toml", 1, "p/src/**"), ("p/tests/t.rs", 2, "p/src"),
                            ("p/src/low.rs", 3, '.join("src")')}, left
            assert list(moves.leaving()) == [("p/src/lib.rs:3", "STAMP"), ("p/src/lib.rs:2", "high")]
            assert moves.named_in(LEDGER) == {"l/.atomic/w.json": {"p/src/high/mod.rs": 2}}
            high = moves.linked({"far-off", "only-derived", "only-tested", "not-linked"})["high"]
            assert high == {"links": {"far-off", "only-derived"}, "links in tests": {"only-tested"}, "features": {"wide"},
                            "reads": {"data/a.json"}, "of the build": set()}, high
            assert moves.linked_by_tests({"far-off", "only-tested"}) == {"only-tested"}
            # A directory whose files go to one place by two entries moves whole, and one they part keeps its name.
            for at, together in (("p/crates/high", True), ("p/crates/deep", False)):
                parted = layers_of(CASE_LAYERS + CASE_DEEP.replace("AT", at))
                deep = Moves(moves.crate, parted, {"high", "deep", "top"}, list(CASE), CASE.get)
                assert ("p/src/high" in deep.whole) is together and set(deep.to) == set(moves.to), deep.whole
            # The root of the crate leaves by its whole path alone: from the package it is the name of any root.
            root = layers_of(CASE_LAYERS.replace('"crate", ', "").replace('["high"]', '["crate", "high"]'))
            gone = Moves(moves.crate, root, {"high"}, list(CASE), {**CASE, "p/tests/t.rs": CASE_ROOT}.get)
            after, _, read = gone.rewritten("p/tests/t.rs", CASE_ROOT)
            assert after == CASE_ROOT.replace("p/src/lib.rs", "p/crates/high/src/lib.rs"), after
            assert read == [(1, "src/lib.rs")], read
            said = io.StringIO()
            show(gone, set(), said)
            assert "the directory of its package: 1\n    p/tests/t.rs:1: const" in said.getvalue(), said.getvalue()
            show(moves, set(), io.StringIO())
            apply(moves, there)
            for name, text in CASE_AFTER.items():
                with open(os.path.join(there, name), encoding="utf-8") as file:
                    after = file.read()
                assert after == text, f"{name}:\n{after}"
            try:
                Moves(moves.crate, layers, {"low"}, list(CASE), CASE.get)
                raise AssertionError("a crate the map gives no place was moved")
            except ValueError as why:
                assert "says no place for low" in str(why)
        finally:
            os.chdir(was)
