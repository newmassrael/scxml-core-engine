#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""Holds the modules of the generator's core to the crates docs/adr/0245 cuts it into.

`layers.toml` beside this file says which crate each module goes to and at which step of the order each crate stands.
A crate that was cut out and is to be cut again has a map of its own beside it, `layers-<name>.toml`, whose `root` names
it; each map is read alike and holds its own crate.
A module may name its own crate and the crates of a lower step. Every other reference is a back reference: it has to be
gone before the two sides can be two crates, since cargo takes no cycle.

A crate marked `closed` is one nothing below may name any more. A back reference into it is refused, in tests as well:
a unit test of a crate below that names a crate above cannot stay where it is once they are two crates. The crates not
yet closed are counted and refuse nothing, so a branch in flight is held to what is done and not to what is planned.

A crate of this repository beside the core that a source names is declared too (`linked`), with the crates that may link
it (`by`) where not every one may: a crate is compiled again when one it links changes, and so is all that is above it.

The directory of the manifest a source is compiled by is another one after a cut, and no compiler says so: the constant
PACKAGE_DIR of the root alone reads it, and a test that names that constant finds its fixtures from any crate.

A file outside the package is compiled in from the copy its build script makes and never from its place in the checkout.
cargo writes down the absolute path of such a file, so a copy of the checkout at another path compiles the crate again.

These last two are asked of the crates already cut out as well: every member of the workspace that has no map. What such
a crate may name, cargo holds, so no layers say anything of it.

    crate_layers.py                     the check
    crate_layers.py --report            the size of each crate and what is left in the way
    crate_layers.py --into CRATE...     every back reference into the crates named, with its file and line
    crate_layers.py --cut CRATE...      what taking those crates out of the rest needs: the files that move, the back
                                        references, and the names that have to be made public
    crate_layers.py --moves CRATE...    where each of those files goes and what each path that names one becomes
                    [--apply TREE]      the same, made in another copy of this tree
    crate_layers.py --self-test         the cases of the reader and of the rules
"""

import argparse
import gc
import glob
import os
import subprocess
import sys
import tempfile
import tomllib
from collections import Counter, defaultdict

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import cut_moves  # noqa: E402
import rust_modules  # noqa: E402
from rust_modules import Crate, Unreadable  # noqa: E402

REPO = os.path.dirname(os.path.dirname(HERE))


# How the crates of this repository are named in Rust, the generator's own among them.
BESIDE = "sce_"
# The directory the members of the workspace that make the generator stand in.
GENERATOR = "sce-build"
# What reads the directory of the manifest a source is compiled by, and the one constant that may.
OWN_MANIFEST = '"CARGO_MANIFEST_DIR"'
PACKAGE_DIR = "PACKAGE_DIR"


def spelled(path, item=None):
    return "::".join(("crate",) + tuple(path) + ((item,) if item else ()))


class Layers:
    """What a layers file declares, held to a crate. `name` is the file's."""

    def __init__(self, text, name="layers.toml"):
        declared = tomllib.loads(text)
        self.root, self.name = declared["root"], name
        self.step, self.closed, self.place, self.links = {}, set(), {}, {}
        self.placed, self.files = {}, {}
        for crate in declared["crate"]:
            name = crate["name"]
            if name in self.step:
                raise ValueError(f"the crate `{name}` is declared twice")
            self.step[name] = crate["step"]
            if crate.get("closed", False):
                self.closed.add(name)
            for entry in crate["modules"]:
                path = tuple(p for p in entry.split("::") if p != "crate")
                if path in self.place:
                    raise ValueError(f"`{entry}` is placed in `{self.place[path]}` and in `{name}`")
                self.place[path] = name
            # Where the crate goes when it is cut: its package, the directory of its manifest, and the one of its
            # sources in it. `files` are the crate's that no module is written in.
            if "package" in crate:
                self.placed[name] = (crate["package"], crate["at"], crate["sources"])
            for entry in crate.get("files", []):
                self.files[entry] = name
        for linked in declared.get("linked", []):
            name, by = linked["name"], linked.get("by")
            if name in self.links:
                raise ValueError(f"the linked crate `{name}` is declared twice")
            unknown = [crate for crate in by or [] if crate not in self.step]
            if unknown:
                raise ValueError(f"`{name}` is linked by `{unknown[0]}`, which is no crate of this file")
            self.links[name] = by

    def of(self, module, item=None):
        """The crate of an item, or of the module when no entry names the item, or None when nothing places it.

        The root has no module above it, so its entry says nothing of the modules below."""
        if item is not None and module + (item,) in self.place:
            return self.place[module + (item,)]
        for length in range(len(module), 0, -1):
            if module[:length] in self.place:
                return self.place[module[:length]]
        return None if module else self.place.get(())

    def faults(self, crate):
        """What the file says that the crate does not, and what the crate has that the file does not place."""
        for path, name in sorted(self.place.items()):
            if path in crate.modules:
                continue
            parent = crate.modules.get(path[:-1])
            if parent is None or path[-1] not in parent.items:
                yield (f"`{'::'.join(path)}` is placed in `{name}` and is no module or item of {self.root}: "
                       "take the entry out, or write the name it has now")
        for path, module in sorted(crate.modules.items()):
            if module.items and self.of(path) is None:
                yield (f"`{'::'.join(path)}` is placed in no crate: add it to the `modules` of the crate whose step is "
                       "the lowest that is above every crate it names")


class Site:
    """One back reference."""

    def __init__(self, source, reference, target, below, above):
        self.source, self.at = source, reference.at
        self.kind, self.test = reference.kind, reference.test
        self.module, self.item, self.target = reference.module, reference.item, target
        self.below, self.above = below, above

    @property
    def where(self):
        return f"{self.source.path}:{self.source.line(self.at)}"

    def __str__(self):
        said = "gives methods to" if self.kind == "impl" else "names"
        if self.kind == "impl":
            return (f"{self.where}: {spelled(self.target[0])} ({self.above}) {said} "
                    f"{spelled(self.module, self.item)} ({self.below})")
        return (f"{self.where}: {spelled(self.module, self.item)} ({self.below}) {said} "
                f"{spelled(*self.target)} ({self.above}){' in a test' if self.test else ''}")


def back_references(crate, layers):
    for source, reference, target in crate.references():
        # An import of a module says no more than the paths written through it, which are read themselves.
        if target == ((), None):
            continue
        below, above = layers.of(reference.module, reference.item), layers.of(*target)
        if None in (below, above) or below == above or layers.step[above] < layers.step[below]:
            continue
        if reference.through is not None and any(layers.of(*held) == above for held in reference.through):
            continue
        yield Site(source, reference, target, below, above)


def link_faults(crate, layers):
    """What the sources name of the other crates of the repository and the file does not let them, and the reverse.

    A unit test may name any: a `[dev-dependencies]` line links nothing to the crate itself."""
    named = set()
    for source in crate.sources:
        for reference in source.references:
            path = reference.path[1:] if reference.path[0] == "::" else reference.path
            if not path or not path[0].startswith(BESIDE) or crate.resolve(reference.module, reference.path) is not None:
                continue
            named.add(path[0])
            below = layers.of(reference.module, reference.item)
            if reference.test or below is None:
                continue
            said = (f"{source.path}:{source.line(reference.at)}: {spelled(reference.module, reference.item)} ({below}) "
                    f"names {'::'.join(path)}")
            if path[0] not in layers.links:
                yield (f"{said}, a crate {layers.name} does not declare: add a `[[linked]]` entry that says which crates "
                       "may link it")
            elif layers.links[path[0]] is not None and below not in layers.links[path[0]]:
                yield (f"{said}, which only {' and '.join(f'`{by}`' for by in layers.links[path[0]])} may link: a "
                       f"change of it would compile `{below}` again, and all that is above. Ask a crate below for what "
                       "is needed, or let the crate above hand it down")
    for name in sorted(set(layers.links) - named):
        yield f"the linked crate `{name}` is named by no source of {layers.root}: take the entry out"


def manifest_faults(crate):
    """Where a source reads the directory of its own manifest, which is another one once its crate is cut out.

    A run-time read of the variable is the package a program is run for, and is not one."""
    for source in crate.sources:
        if OWN_MANIFEST not in source.text:
            continue
        words = source.words
        for i, word in enumerate(words):
            if word not in ("env", "option_env") or words[i + 1:i + 3] != ["!", "("]:
                continue
            if words[i + 3] != OWN_MANIFEST:
                continue
            item = i
            while item and words[item - 1] not in (";", "{", "}"):
                item -= 1
            if any(words[at:at + 2] == ["const", PACKAGE_DIR] for at in range(item, i)):
                continue
            yield (f"{source.path}:{source.line(i)}: `{word}!({OWN_MANIFEST})` is the directory of the "
                   "crate this file is compiled in, and the file may go to another: a unit test names "
                   f"`crate::{PACKAGE_DIR}`, that of the package sce-build in every crate")


def package_of(root):
    """The directory of the manifest that builds the crate whose root file is `root`."""
    at = os.path.dirname(root)
    while not os.path.exists(os.path.join(at, "Cargo.toml")):
        above = os.path.dirname(at)
        if above == at:
            raise Unreadable(f"{root}: no manifest stands in a directory above it")
        at = above
    return at


def read_manifest(at):
    with open(os.path.join(at, "Cargo.toml"), "rb") as file:
        return tomllib.load(file)


def cut_out(mapped, manifest):
    """The root files of the crates of the generator beside those of `mapped`, which a map holds: of each member of the
    workspace that stands in the generator's directory, the file its manifest names."""
    for member in manifest(".")["workspace"]["members"]:
        if member.split("/")[0] != GENERATOR:
            continue
        root = os.path.normpath(os.path.join(member, manifest(member).get("lib", {}).get("path", "src/lib.rs")))
        if root not in mapped:
            yield root


def place_faults(crate):
    """Where the crate compiles a file in by its place in the checkout, outside the package.

    A unit test may: what it reads is compiled for a test build alone, and no crate above is built of one."""
    package = package_of(crate.root)
    for source in crate.sources:
        for file, at, test in source.compiled:
            if not test and os.path.relpath(file, package).split(os.sep)[0] == os.pardir:
                yield (f"{source.path}:{source.line(at)}: {file} is compiled in by its place, outside the package "
                       f"{package}: a copy of the checkout at another path compiles the crate again. Have the build "
                       "script copy it, and compile it in from the copy (`checkout_file!`)")


def check(crate, layers):
    """(the faults, the back references that remain where the order is not closed)."""
    faults, open_sites = [*layers.faults(crate), *link_faults(crate, layers), *manifest_faults(crate),
                          *place_faults(crate)], []
    for site in back_references(crate, layers):
        if site.above in layers.closed:
            faults.append(f"{site}. `{site.above}` is closed: nothing below may name it. Move what is named to the crate "
                          "of the lowest step that uses it, or let the crate above hand it down")
        else:
            open_sites.append(site)
    return faults, open_sites


def report(crate, layers, out):
    code = Counter()
    for path, module in crate.modules.items():
        code[layers.of(path)] += module.code
    print(f"{'crate':<16}{'step':>5}{'code KB':>9}  closed", file=out)
    for name, step in layers.step.items():
        print(f"{name:<16}{step:>5}{code[name] / 1000:>9.0f}  {'yes' if name in layers.closed else ''}", file=out)
    sites = list(back_references(crate, layers))
    pairs, tests, targets, users = Counter(), Counter(), Counter(), defaultdict(set)
    for site in sites:
        pair = (site.below, site.above)
        if site.test:
            tests[pair] += 1
            continue
        pairs[pair] += 1
        targets[(site.above,) + site.target] += 1
        users[(site.above,) + site.target].add(site.module)
    print(f"\nback references: {sum(pairs.values())} to {len(targets)} names, and {sum(tests.values())} in tests",
          file=out)
    print(f"\n{'from':<16}{'to':<16}{'sites':>7}{'in tests':>10}", file=out)
    for pair in sorted(set(pairs) | set(tests), key=lambda p: (-pairs[p], -tests[p], p)):
        print(f"{pair[0]:<16}{pair[1]:<16}{pairs[pair]:>7}{tests[pair]:>10}", file=out)
    print(f"\n{'sites':>5}{'modules':>9}  what they name", file=out)
    for target, sites_of in targets.most_common(60):
        print(f"{sites_of:>5}{len(users[target]):>9}  {spelled(*target[1:])} ({target[0]})", file=out)


def cut(crate, layers, out_of, out):
    """What has to be done before the crates named are taken out of the rest."""
    def part(module, item=None):
        name = layers.of(module, item)
        return name if name in out_of else None

    def step(name):
        return 0 if name is None else layers.step[name]

    def shown(name):
        return name or "the rest"

    moves, sites, opened = defaultdict(set), [], defaultdict(set)
    for source in crate.sources:
        for path in source.modules:
            if part(path) is not None:
                moves[part(path)].add(os.path.relpath(source.path, REPO))
    held_in = {path: source for source in crate.sources for path in source.modules}
    members = defaultdict(list)
    for source in crate.sources:
        for module, name, member, at, seen, method in source.members:
            if seen is not None:
                members[member].append((part(module), module, name, at, seen, method))

    def opens(above, module, said, at, below):
        source = held_in[module]
        where = f"{os.path.relpath(source.path, REPO)}:{source.line(at)}"
        opened[(shown(above), f"{spelled(module)}::{said}" if module else f"crate::{said}", where)].add(shown(below))

    named, tests = defaultdict(set), defaultdict(set)
    for source, reference, target in crate.references():
        below, above = part(reference.module, reference.item), part(*target)
        if below == above or target == ((), None):
            continue
        if reference.through is not None and any(part(*held) == above for held in reference.through):
            continue
        named[below].add(target)
        if step(above) >= step(below):
            sites.append(Site(source, reference, target, shown(below), shown(above)))
            continue
        module, item = target
        ways = [(module[:n], module[n]) for n in range(len(module))] + ([(module, item)] if item else [])
        if any(name in crate.modules[path].tests for path, name in ways):
            tests[(shown(above), spelled(module, item))].add(shown(below))
            continue
        held = crate.modules[module]
        if item in held.items and item not in held.public:
            opens(above, module, item, held.at[item], below)
        through = []
        after = crate.followed(reference.module, reference.path, through=through)[1] if reference.path else []
        for _, of, name, at, _, _ in members.get(after[0], ()) if after else ():
            if (of, name) == target:
                opens(above, module, f"{name}.{after[0]}", at, below)
        for by, name in through:
            if name not in crate.modules[by].given and part(by) == above:
                opens(above, by, f"{name} (a `use`)", crate.modules[by].bound[name], below)
        for length in range(len(module)):
            parent, child = crate.modules[module[:length]], module[length]
            if child not in parent.open and part(module[:length]) == above:
                opens(above, module[:length], f"{child} (a module)", parent.at[child], below)
    # A member written after its type is known by the path; one reached through a value is asked for by its name alone,
    # which many types share: it is listed where the crate that reaches a member of that name, by a call where it is a
    # method, names the type too and sees the member today.
    for source in crate.sources:
        for member, uses in source.reached.items():
            for within, _, called, _ in uses:
                below = part(within)
                for above, module, name, at, seen, method in members.get(member, ()):
                    if (step(above) < step(below) and (module, name) in named[below] and called == method
                            and within[:len(seen)] == seen):
                        opens(above, module, f"{name}.{member}", at, below)
    for name in sorted(moves, key=step):
        print(f"{name}: {len(moves[name])} files", file=out)
        for path in sorted(moves[name]):
            print(f"    {path}", file=out)
    print(f"\nback references: {sum(not s.test for s in sites)}, and {sum(s.test for s in sites)} in tests", file=out)
    for site in sites:
        print(f"    {site}", file=out)
    print(f"\nnames only a test build of the crate below has: {len(tests)}. A test above has none of them: its crate "
          "says the same at its own root, or the test asks for what is public", file=out)
    for (above, name), below in sorted(tests.items()):
        print(f"    {name} ({above}), for {', '.join(sorted(below))}", file=out)
    print(f"\nnames to make public: {len(opened)}. A member of a type the crate never names, and a field only a literal "
          "or a pattern names, are not read here: the compiler lists them", file=out)
    for (above, name, where), below in sorted(opened.items(), key=lambda o: (o[0][0], o[0][2].split(":")[0], o[0][1])):
        print(f"    {where}: {name} ({above}), for {', '.join(sorted(below))}", file=out)


def tracked():
    listed = subprocess.run(["git", "ls-files", "-z"], capture_output=True, check=True).stdout
    return [path for path in listed.decode("utf-8").split("\0") if path]


def read_text(path):
    """The text of a file of the tree, or None for one that holds none and for a link."""
    if os.path.islink(path) or not os.path.isfile(path):
        return None
    with open(path, "rb") as file:
        held = file.read()
    try:
        return held.decode("utf-8")
    except UnicodeDecodeError:
        return None


def dependencies(manifest):
    """The names a manifest gives the crates it links, a test's among them."""
    with open(manifest, "rb") as file:
        declared = tomllib.load(file)
    tables = [declared, *declared.get("target", {}).values()]
    return {name for table in tables for kind in ("dependencies", "dev-dependencies") for name in table.get(kind, {})}


def maps():
    """Every map beside this file: the core's, and that of each crate cut out of it that is to be cut again."""
    for path in sorted(glob.glob(os.path.join(HERE, "layers*.toml"))):
        with open(path, encoding="utf-8") as text:
            yield Layers(text.read(), os.path.basename(path))


def the_map_of(declared, names):
    """The one map that declares every crate of `names`."""
    found = [layers for layers in declared if all(name in layers.step for name in names)]
    if len(found) != 1:
        said = "; ".join(f"{layers.name}: {', '.join(layers.step)}" for layers in found or declared)
        sys.exit(f"{'more than one map declares' if found else 'no map declares'} {', '.join(names)}. {said}")
    return found[0]


CASES = {
    "Cargo.toml": "[package]",
    "lib.rs": """
        pub mod low;
        pub mod high;
        pub mod beside;
        pub mod given;
        #[path = "elsewhere/placed.rs"]
        mod placed;
        pub use high::Door as Way;
        pub fn root_fn() {}
    """,
    "low.rs": """
        // crate::high::Commented is prose.
        const TEXT: &str = "crate::high::Quoted";
        const RAW: &str = r#"crate::high::Raw"#;
        const LIFE: &'static str = "";
        pub struct Kept { pub(crate) shut: u8, pub open: u8, own: u8, pub(crate) told: u8 }
        pub(crate) struct Shut;
        pub struct Free;
        impl Kept { pub(crate) fn hidden(&self) {} pub fn shown(&self) {} pub(super) fn near(&self) {} }
        impl Kept { pub(crate) fn made() -> Kept { todo() } }
        pub(crate) mod inner { pub struct Deep; }
        pub(crate) use inner::Deep as Lent; pub use inner::Deep as Given;
        #[cfg(test)]
        impl Kept { fn only_tested(&self) {} }
        #[cfg(test)]
        pub(crate) fn probe() {}
        fn by_path() { crate::high::by_path(); }
        fn by_super() { super::high::deep::by_super(); }
        fn by_import() { use crate::high::{deep::{self, Grouped}, Renamed as R}; deep::through(); R::new(); }
        fn by_root() { crate::Way::open(); }
        fn by_macro() { println!("{}", crate::high::IN_MACRO); }
        fn by_range() { let _ = 0..crate::high::by_path(); Kept { shut: 0, ..crate::high::Renamed::new() } }
        fn by_given() { crate::given::Beyond::new(); crate::high::deep::Lent::new(); crate::given::Held::new(); }
        fn links() { sce_far::called(Vec::<u8>::new() as ::sce_far::Rooted); }
        #[cfg(test)]
        mod tests { use crate::high::Tested; fn uses() { sce_far::tested(); } }
    """,
    "high/mod.rs": """
        pub mod deep;
        pub struct Door; pub struct Renamed; pub struct Tested; pub const IN_MACRO: u8 = 0;
        pub fn by_path() {}
        impl crate::low::Kept { pub fn given(&self) {} }
        impl Clone for crate::low::Shut { fn clone(&self) -> Self { crate::low::Shut } }
        trait Own {}
        impl Own for crate::low::Free {}
        impl From<Door> for crate::low::Free { fn from(_: Door) -> Self { crate::low::Free } }
        fn allowed(kept: &crate::low::Kept) -> u8 { kept.hidden(); kept.shown(); kept.shut }
        fn deeper() -> crate::low::inner::Deep { crate::low::inner::Deep }
        fn members(door: Door) { crate::low::Kept::made().near(); door.own.told(); }
        fn renamed(_: crate::low::Lent, _: crate::low::Given) {}
        fn links() { sce_far::called_from_above(); }
        #[cfg(test)]
        mod tests { fn uses() { crate::low::probe(); } }
    """,
    "high/deep.rs": "pub use sce_far::Lent; pub struct Grouped; pub fn by_super() {} pub fn through() {}",
    "beside.rs": "use crate::high::*; fn by_glob() -> Door { Door::open() } fn root() { crate::root_fn() }",
    # It gives another crate on whole, so a name it does not hold is no name of this one.
    "given.rs": "pub use sce_far::*; pub struct Held;",
    "elsewhere/placed.rs": "fn far() { crate::high::Door::open(); }",
}
# Who may read the directory of the manifest: the constant, by itself or through a function, and nothing else.
CASE_MANIFEST = """
    pub(crate) const PACKAGE_DIR: &str = up(env!("CARGO_MANIFEST_DIR"), 1);
    fn asked() -> Option<OsString> { std::env::var_os("CARGO_MANIFEST_DIR") }
    fn built() -> &'static str { include_str!(concat!(env!("OUT_DIR"), "/env!(CARGO_MANIFEST_DIR)")) }
    fn named() -> PathBuf { Path::new(crate::PACKAGE_DIR).join("..") }
    fn read() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("..") }
    const TEXT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/a"));
    fn after() { let _ = crate::PACKAGE_DIR; let _ = option_env!("CARGO_MANIFEST_DIR"); }
"""
# What a crate may compile in by a path: a file of its package, and one outside it from a copy or in a test.
CASE_PLACES = """
    const OWN: &str = include_str!("words.txt");
    const BESIDE: &[u8] = include_bytes!("../data/words.bin");
    include!(concat!(env!("OUT_DIR"), "/made.rs"));
    const COPIED: &str = checkout_file!("docs/words.md");
    const PLACED: &str = include_str!("../../docs/words.md");
    fn within() -> usize { include_str!(r"../../docs/more.md").len() }
    include!("../../shared.rs");
    #[cfg(test)]
    mod tests { const READ: &str = include_str!("../../docs/words.md"); }
"""
CASE_LAYERS = """
root = "lib.rs"
[[crate]]
name = "low"
step = 1
modules = ["low", "placed"]
[[crate]]
name = "high"
step = 2
closed = true
modules = ["high", "given"]
[[crate]]
name = "beside"
step = 2
modules = ["beside", "crate"]
[[linked]]
name = "sce_far"
"""


def self_test():
    rust_modules.self_test()
    with tempfile.TemporaryDirectory() as at:
        for name, text in CASES.items():
            path = os.path.join(at, name)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8") as file:
                file.write(text)
        crate = Crate(os.path.join(at, "lib.rs"))
        layers = Layers(CASE_LAYERS)
        assert not list(layers.faults(crate)), list(layers.faults(crate))
        found = {(s.item, spelled(*s.target), s.test) for s in back_references(crate, layers) if s.below == "low"}
        expected = {
            ("by_path", "crate::high::by_path", False),
            ("by_super", "crate::high::deep::by_super", False),
            ("by_import", "crate::high::deep", False),
            ("by_import", "crate::high::deep::Grouped", False),
            ("by_import", "crate::high::Renamed", False),
            ("by_import", "crate::high::deep::through", False),
            ("by_root", "crate::high::Door", False),
            ("by_macro", "crate::high::IN_MACRO", False),
            ("by_given", "crate::given::Held", False),
            ("by_range", "crate::high::by_path", False),
            ("by_range", "crate::high::Renamed", False),
            (None, "crate::high::Tested", True),
            ("Kept", "crate::high::Kept", False),
            ("Shut", "crate::high::Shut", False),
            ("far", "crate::high::Door", False),
        }
        assert found == expected, (found - expected, expected - found)
        # Two crates of one step may not name each other, and an import by glob is followed.
        beside = {spelled(*s.target) for s in back_references(crate, layers) if s.below == "beside"}
        assert beside == {"crate::high", "crate::high::Door"}, beside
        # A closed crate refuses, one that is not closed counts.
        refused, remain = check(crate, layers)
        assert len(refused) == len(expected) + 1 + len(beside) + 1, refused
        assert not remain, [str(s) for s in remain]
        refused, remain = check(crate, Layers(CASE_LAYERS.replace("closed = true", "closed = false")))
        assert not refused and remain, refused
        # Another crate of the repository is named by the crates its entry lets, by any where it says none, and by a
        # test of every crate; one no entry declares, and an entry nothing names, are refused.
        assert not list(link_faults(crate, layers)), list(link_faults(crate, layers))
        above = Layers(CASE_LAYERS.replace('"sce_far"', '"sce_far"\nby = ["high"]'))
        said = sorted(f.split(": ", 1)[1].split(", ")[0] for f in link_faults(crate, above))
        assert said == ["crate::low::links (low) names sce_far::Rooted",
                        "crate::low::links (low) names sce_far::called"], said
        said = " ".join(link_faults(crate, Layers(CASE_LAYERS.replace("sce_far", "sce_gone"))))
        assert said.count("does not declare") == 5 and "`sce_gone` is named by no source" in said, said
        # The directory of the manifest is read by the constant of the root alone.
        own = os.path.join(at, "own.rs")
        with open(own, "w", encoding="utf-8") as file:
            file.write(CASE_MANIFEST)
        said = [fault.removeprefix(f"{own}:").split(":")[0] for fault in manifest_faults(Crate(own))]
        assert said == ["6", "7", "8"], said
        # A file outside the package is compiled in from a copy, but by a test.
        package = os.path.join(at, "package")
        os.makedirs(os.path.join(package, "src"))
        with open(os.path.join(package, "Cargo.toml"), "w", encoding="utf-8") as file:
            file.write("[package]\n")
        placed = os.path.join(package, "src", "lib.rs")
        with open(placed, "w", encoding="utf-8") as file:
            file.write(CASE_PLACES)
        said = [fault.removeprefix(f"{placed}:").split(":")[0] for fault in place_faults(Crate(placed))]
        assert said == ["6", "7", "8"], said
        # The crates cut out are the members of the workspace in the generator's directory, but for those of a map.
        members = {".": {"workspace": {"members": ["sce-build", "sce-build-far", "sce-build/src", "sce-build/crates/a"]}},
                   "sce-build": {"lib": {"path": "crates/top/lib.rs"}}, "sce-build/src": {"lib": {"path": "lib.rs"}},
                   "sce-build/crates/a": {"package": {}}}
        said = list(cut_out({"sce-build/src/lib.rs"}, members.__getitem__))
        assert said == ["sce-build/crates/top/lib.rs", "sce-build/crates/a/src/lib.rs"], said
        said = list(cut_out({"sce-build/src/lib.rs", "sce-build/crates/a/src/lib.rs"}, members.__getitem__))
        assert said == ["sce-build/crates/top/lib.rs"], said
        # A command of some crates is of the one map that declares them all, and two maps may name a crate alike.
        near = Layers(CASE_LAYERS)
        far = Layers(CASE_LAYERS.replace('name = "beside"', 'name = "aside"'), "layers-x.toml")
        assert the_map_of([near, far], ["aside", "high"]) is far and the_map_of([near, far], ["beside"]) is near
        for names in (["beside", "aside"], ["high"], ["gone"]):
            try:
                the_map_of([near, far], names)
                raise AssertionError(f"{names} is declared by no one map and was found in one")
            except SystemExit as why:
                assert ", ".join(names) in str(why), why
        # An entry of a module that is gone, and a module no entry places.
        said = " ".join(Layers(CASE_LAYERS.replace('"low", "placed"', '"low", "gone"')).faults(crate))
        assert "`gone` is placed" in said and "`placed` is placed in no crate" in said, said
        # An item placed apart from its module goes where its own entry says.
        apart = Layers(CASE_LAYERS.replace('modules = ["high", ', 'modules = ["high", "low::Shut", '))
        assert apart.of(("low",), "Shut") == "high" and apart.of(("low",), "Kept") == "low"
        # What a cut has to open: an item, a method, a field, a function of a type, an import and a module that are not
        # public, and no public one; no member the crate above does not see today, and none it asks for as what it is
        # not; and what only a test build of the crate below has.
        with open(os.path.join(at, "cut"), "w+", encoding="utf-8") as out:
            cut(crate, layers, {"high"}, out)
            out.seek(0)
            said = out.read()
        for name in ("low::Shut", "low::Kept.hidden", "low::Kept.shut", "low::Kept.near", "low::Kept.made",
                     "low::Lent (a `use`)", "low::inner (a module)", "low::probe"):
            assert f"crate::{name} (the rest), for high" in said, said
        said = said[said.index("names to make public"):]
        for name in ("Kept.shown", "Kept.open", "Kept.own", "Kept.told", "Given", "inner::Deep", "low::Kept (the rest)",
                     "probe"):
            assert name not in said, said
    cut_moves.self_test(Crate, Layers)
    print("crate_layers: the reader's cases, the rules' and the moves' hold")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--report", action="store_true")
    parser.add_argument("--into", nargs="+", metavar="CRATE")
    parser.add_argument("--cut", nargs="+", metavar="CRATE")
    parser.add_argument("--moves", nargs="+", metavar="CRATE")
    parser.add_argument("--apply", metavar="TREE")
    parser.add_argument("--self-test", action="store_true")
    asked = parser.parse_args()
    if asked.self_test:
        return self_test()
    # What is read stays to the end, and the collector, which looks for what does not, walks all of it again and again.
    gc.disable()
    declared = list(maps())
    os.chdir(REPO)
    if asked.report:
        for layers in declared:
            print(f"{layers.root}, by {layers.name}")
            report(Crate(layers.root), layers, sys.stdout)
        return None
    named = asked.into or asked.cut or asked.moves
    if named:
        layers = the_map_of(declared, named)
        crate, named = Crate(layers.root), set(named)
    if asked.into:
        for site in back_references(crate, layers):
            if site.above in named:
                print(site)
        return None
    if asked.cut:
        return cut(crate, layers, named, sys.stdout)
    if asked.moves:
        moves = cut_moves.Moves(crate, layers, named, tracked(), read_text)
        if asked.apply is None:
            manifest = os.path.join(package_of(layers.root), "Cargo.toml")
            return cut_moves.show(moves, dependencies(manifest), sys.stdout)
        if os.path.realpath(asked.apply) == os.path.realpath(REPO):
            sys.exit("the moves are made in another copy of the tree they are read from, never in it")
        moved, changed = cut_moves.apply(moves, asked.apply)
        print(f"{moved} files moved and {changed} texts rewritten in {asked.apply}")
        return None
    faults, held = [], []
    for layers in declared:
        crate = Crate(layers.root)
        said, remain = check(crate, layers)
        faults += said
        code = sum(not s.test for s in remain)
        held.append(f"{layers.name}: {len(crate.sources)} files in {len(layers.step)} crates, {len(layers.closed)} of "
                    f"them closed; {code} back references remain, and {len(remain) - code} in tests")
    beside = [Crate(root) for root in cut_out({layers.root for layers in declared}, read_manifest)]
    for each in beside:
        faults += [*manifest_faults(each), *place_faults(each)]
    if faults:
        sys.exit("\n".join(faults))
    print("\n".join(held))
    print(f"{len(beside)} crates cut out, with {sum(len(each.sources) for each in beside)} files")
    return None


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Unreadable as why:
        sys.exit(str(why))
