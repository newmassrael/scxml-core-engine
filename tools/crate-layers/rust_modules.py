# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The modules of a Rust crate and the paths each of its items writes, read off the crate's text.

No compiler is run, so the answer is had in seconds where a build of sce-build takes minutes and gigabytes. What is
read is the module tree (a file of its own, `#[path = "..."]`, an inline `mod`), the items of each module and who may
name them, its imports (grouped, renamed, by glob, inside a block) and every path of two segments or more.
`Crate.resolve` follows a path through the imports and the re-exports to the module and the item it means.

Not read as a reference: a method or a field reached through a value (`x.f()` names no path), and a name a macro
makes. Neither hides a reference between modules: the value's type was named by a path, and a path written as a
macro's argument is read as any other. What `x.f` does need, once the two sides are two crates, is that `f` be
public, so the names reached through a value and the members that are not public are kept beside the references. So
are the files a source compiles in by the path of one.
"""

import os
import re
from bisect import bisect_left
from functools import cached_property

# How many block comments one may hold, one in the other, and how many `#` a raw string is closed by, as this reader
# follows them: no regular expression counts either, and a source with more is refused.
NESTED, HASHES = 4, 8


def _comment(holds):
    """A block comment, which may hold others."""
    return r"/\*(?:[^*/]++|\*(?!/)|/(?!\*)" + ("|" + _comment(holds - 1) if holds else "") + r")*+\*/"


_RAW = "|".join("r" + r"\#" * n + '".*?"' + r"\#" * n for n in range(HASHES + 1))
# The next word, past the white space and the comments before it. One call of the engine cuts a whole text: the
# generator's are five million words, and a call for each took more than half of a check somebody waits for.
WORD = re.compile(
    rf"""
    (?: \s++ | //[^\n]*+ | {_comment(NESTED)} )*+
    (?: r\#(?=[A-Za-z_]) )?
    (
        (?:b|c)?"(?:[^"\\]++|\\.)*+"
      | (?:b|c)?(?:{_RAW})
      | b?'(?:[^'\\\n]|\\(?:x[0-9a-fA-F]{{2}}|u\{{[0-9a-fA-F_]*\}}|.))'
      | '[A-Za-z_]\w*+
      | \d\w*+(?:\.\d\w*+)?
      | [A-Za-z_]\w*+
      | ::
      | \.\.[.=]?
      | /\*
      | \S
    )
    """,
    re.X | re.S,
)
# What is written behind a text before it is cut: a line's end, which a comment on the last line runs to, and a word no
# source holds, so the white space and the comments a text ends with stand before a word as any other.
END = "\n\0"
TEST_ONLY = re.compile(r"cfg\((all\()?(\w*[^)]*,)?test[,)]")
CLOSED_BY = {"(": ")", "[": "]", "{": "}"}
CLOSES = set(CLOSED_BY.values())
QUALIFIERS = {"pub", "async", "unsafe", "extern", "default", "const"}
# The words an expression or a type may stand after. A `::` behind any other word goes on with that word's path.
BEFORE_A_PATH = {"as", "break", "dyn", "else", "for", "if", "impl", "in", "match", "mut", "ref", "return", "where",
                 "while", "yield"}
# The macros that compile a file in, by a path from the file that writes it.
COMPILES_IN = {"include", "include_bytes", "include_str"}
# The words a body is read at. What stands between two of them names nothing and closes nothing.
TURNS = COMPILES_IN | {"#", "{", "}", ".", "::", "use"}
MARKED = TURNS | CLOSES | set(CLOSED_BY)


class Unreadable(Exception):
    """A source this reader cannot follow, with the file and the place."""


def words_of(text):
    """Every word of a source but its white space and its comments, as it is written, and a raw name without `r#`."""
    if "r" + "#" * (HASHES + 1) + '"' in text:
        raise Unreadable(f"a raw string is closed by more than {HASHES} `#`: give HASHES what it needs")
    words = WORD.findall(text + END)
    words.pop()
    if "/*" in words:
        raise Unreadable(f"a block comment is not closed, or holds more than {NESTED} others one in the other")
    return words


def groups(words, among):
    """The index of the word that closes the group each opening word opens, the indices of both `among` those given."""
    closes, open_at = {}, []
    for i in among:
        word = words[i]
        if word in CLOSED_BY:
            open_at.append(i)
        elif word in CLOSES:
            if not open_at or CLOSED_BY[words[open_at[-1]]] != word:
                raise Unreadable(f"word {i} ({word}) closes no group")
            closes[open_at.pop()] = i
    if open_at:
        raise Unreadable(f"word {open_at[-1]} opens a group nothing closes")
    return closes


is_ident = str.isidentifier


def is_literal(word):
    """Whether a word is a string or a character, whose text names nothing: no other of two marks or more ends so."""
    return len(word) > 1 and word[-1] in "\"'#"


def unquoted(literal):
    return literal[literal.index('"') + 1:literal.rindex('"')]


def paths_of(words):
    """The paths among the words of a type or a trait, in order."""
    out, joined = [], False
    for word in words:
        if word == "::":
            joined = True
        elif is_ident(word):
            if joined and out:
                out[-1].append(word)
            else:
                out.append([word])
            joined = False
        else:
            joined = False
    return out


class Module:
    """One module: what it defines, what it imports, and how much code its items are."""

    def __init__(self, path):
        self.path = path
        self.items = {}     # name -> the word that declares it
        self.public = set()  # the items declared `pub`
        self.children = {}  # name -> the child module's path
        self.open = set()   # the child modules declared `pub`
        self.at = {}        # an item or a child module -> the index of the word its declaration starts at
        self.tests = set()  # the items and child modules only a test build has
        self.imports = {}   # name -> the path it is bound to
        self.given = set()  # the imports declared `pub`, and so names of the module to any other crate
        self.bound = {}     # an import's name -> the index of the word it is written at
        self.globs = []     # the paths imported by glob
        self.held = []      # (words, i, end): its items outside tests

    @property
    def code(self):
        """The bytes of its items outside tests, without comments and white space."""
        return sum(len(word) for words, i, end in self.held for word in words[i:end])


class Reference:
    """A path an item writes, or a type an `impl` block gives methods to."""

    __slots__ = ("module", "item", "kind", "path", "at", "test", "through")

    def __init__(self, module, item, kind, path, at, test, through=None):
        self.module, self.item, self.kind = module, item, kind
        self.path, self.at, self.test = path, at, test
        # Of an `impl` of a trait: the trait and the types it is given that this crate holds, each (module, item).
        self.through = through


class Source:
    """What one file holds, before a path it writes is followed. Each `at` is the index of a word."""

    def __init__(self, path, module, test):
        self.path = path
        with open(path, encoding="utf-8") as text:
            self.text = text.read()
        self.words = words_of(self.text)
        marked = [i for i, word in enumerate(self.words) if word in MARKED]
        self.closes = groups(self.words, marked)
        self.turns = [i for i in marked if self.words[i] in TURNS]
        self.modules = {}
        self.elsewhere = []   # (parent module, name, `#[path]` or None, test): a module in another file
        self.references = []
        self.inherent = []    # (module, type path, at, test): an `impl` block of no trait
        self.traits = []      # (module, type path, at, test, paths): an `impl` block of a trait, and the paths it writes
        # (module, type, member, at, seen, method): a field or an associated item, and the module it is seen below,
        # None where it is `pub`
        self.members = []
        self.reached = {}     # member -> [(module, at, called, test)]: what is reached through a value
        self.compiled = []    # (the file, at, test): a file compiled in by the path a literal gives it
        self.test = test
        self._items(0, len(self.words), module)

    @cached_property
    def _starts(self):
        """Where each word stands in the text. Read when a line is asked for: of most sources none is."""
        return [found.start(1) for found in WORD.finditer(self.text + END)]

    def line(self, at):
        return self.text.count("\n", 0, self._starts[at]) + 1

    def _attributes(self, i):
        """(the index after the attributes at i, whether they keep what follows to a test, its `#[path]`)."""
        test, placed = False, None
        while i < len(self.words) and self.words[i] == "#":
            opens = i + 2 if self.words[i + 1] == "!" else i + 1
            if self.words[opens] != "[":
                break
            end = self.closes[opens]
            body = "".join(word for word in self.words[opens + 1:end] if not is_literal(word))
            if body == "test" or TEST_ONLY.match(body):
                test = True
            if body == "path=":
                placed = unquoted(self.words[end - 1])
            i = end + 1
        return i, test, placed

    def _visibility(self, i, module):
        """(the index after the visibility at i, the module it lets what follows be seen below, None for `pub`)."""
        if self.words[i] != "pub":
            return i, module
        if self.words[i + 1] != "(":
            return i + 1, None
        end = self.closes[i + 1]
        within, seen = [w for w in self.words[i + 2:end] if w not in ("in", "::")], module
        for word in within:
            seen = {"crate": (), "self": seen, "super": seen[:-1]}.get(word, seen + (word,))
        return end + 1, seen

    def _declared(self, k):
        """The index of the word that says what an item is, past the qualifiers at k."""
        words = self.words
        while words[k] in QUALIFIERS:
            if words[k] == "const" and words[k + 1] not in ("fn", "unsafe", "async", "extern"):
                break
            if words[k] == "extern" and words[k + 1] == "crate":
                break
            k += 2 if is_literal(words[k + 1]) else 1
        return k

    def _end(self, i, end, braces):
        """The index after the item that starts at i: past a ';' of its level, or past its '{...}' when braces."""
        while i < end:
            word = self.words[i]
            if word == ";":
                return i + 1
            if word in CLOSED_BY:
                close = self.closes[i]
                if word == "{" and braces:
                    return close + 1
                i = close + 1
                continue
            i += 1
        return end

    def _leaves(self, i, end, prefix, out):
        """The leaves of a `use` tree, each (the name it binds or '*', the path, the word it is written at)."""
        path = list(prefix)
        if i < end and self.words[i] == "::":
            path.append("::")
            i += 1
        last = i
        while i < end:
            word = self.words[i]
            if word == "{":
                close, start = self.closes[i], i + 1
                while start < close:
                    stop = start
                    while stop < close and self.words[stop] != ",":
                        stop = self.closes[stop] + 1 if self.words[stop] in CLOSED_BY else stop + 1
                    self._leaves(start, stop, path, out)
                    start = stop + 1
                return
            if word == "*":
                out.append(("*", path, last))
                return
            if word == "as":
                if path[-1] == "self":
                    path = path[:-1]
                out.append((self.words[i + 1], path, last))
                return
            if word != "::":
                path.append(word)
                last = i
            i += 1
        if path and path[-1] == "self":
            path = path[:-1]
        if path:
            out.append((path[-1], path, last))

    def _items(self, i, end, path):
        module = self.modules.setdefault(path, Module(path))
        words = self.words
        while i < end:
            start = i
            i, test, placed = self._attributes(i)
            if i >= end:
                break
            outer, self.test = self.test, self.test or test
            k, seen = self._visibility(i, path)
            public = seen is None
            k = self._declared(k)
            word, name = words[k], None
            if word == "use":
                stop = self._end(k, end, False)
                leaves = []
                self._leaves(k + 1, stop - 1, [], leaves)
                for bound, target, at in leaves:
                    if bound == "*":
                        module.globs.append(target)
                    elif bound != "_":
                        module.imports[bound] = target
                        module.bound[bound] = at
                        if public:
                            module.given.add(bound)
                    self._refer(path, None, "use", target, at)
            elif word == "mod":
                name = words[k + 1]
                module.children[name] = path + (name,)
                if words[k + 2] == ";":
                    stop = k + 3
                    self.elsewhere.append((path, name, placed, self.test))
                else:
                    stop = self.closes[k + 2] + 1
                    self._items(k + 3, stop - 1, path + (name,))
            elif word in ("fn", "struct", "enum", "union", "trait"):
                name = words[k + 1]
                stop = self._end(k, end, True)
                module.items[name] = word
                if word in ("struct", "union") and words[stop - 1] == "}":
                    self._fields(path, name, k, stop)
            elif word in ("type", "const", "static"):
                name = words[k + 2] if words[k + 1] == "mut" else words[k + 1]
                stop = self._end(k, end, False)
                module.items[name] = word
            elif word == "impl":
                stop = self._end(k, end, True)
                name = self._impl(k, stop, path)
            elif word == "macro_rules":
                name = words[k + 2]
                stop = self.closes[k + 3] + 1
                if stop < end and words[stop] == ";":
                    stop += 1
                module.items[name] = "macro"
            elif word == "{":  # extern "C" { ... }
                stop = self.closes[k] + 1
            elif is_ident(word) or word == "::":  # a macro called where an item stands
                stop = self._end(k, end, True)
                if stop < end and words[stop] == ";":
                    stop += 1
            else:
                stop = k + 1
            if word == "mod" or word != "impl" and name in module.items:
                module.at.setdefault(name, i)
                if self.test:
                    module.tests.add(name)
            if public and word == "mod":
                module.open.add(name)
            elif public and name in module.items:
                module.public.add(name)
            if word != "mod" and not self.test:
                module.held.append((words, start, stop))
            if word not in ("use", "mod"):
                self._body(k, stop, path, name or word)
            self.test = outer
            i = stop

    def _fields(self, module, name, i, stop):
        """The named fields of the struct whose body ends at stop."""
        open_at = next((k for k in range(i, stop) if self.words[k] == "{" and self.closes[k] == stop - 1), None)
        k = stop if open_at is None else open_at + 1
        while k < stop - 1:
            k, _, _ = self._attributes(k)
            k, seen = self._visibility(k, module)
            if self.words[k + 1:k + 2] == [":"]:
                self.members.append((module, name, self.words[k], k, seen, False))
            while k < stop - 1 and self.words[k] != ",":
                if self.words[k] in CLOSED_BY:
                    k = self.closes[k]
                elif self.words[k] == "<":
                    k = self._past_angles(k) - 1
                k += 1
            k += 1

    def _impl(self, i, stop, path):
        """The name of the type the `impl` at i is of; records it and its members when the block is of no trait."""
        words = self.words
        k = i + 1
        if words[k] == "<":
            k = self._past_angles(k)
        halves, half = [], []
        while words[k] != "{" and words[k] != "where":
            if words[k] == "for" and words[k + 1] != "<":
                halves.append(half)
                half = []
            else:
                half.append(words[k])
            k += 1
        halves.append(half)
        of = []
        for n, word in enumerate(halves[-1]):
            if word in ("::", "&", "mut", "dyn", "!") or word.startswith("'"):
                continue
            if not is_ident(word):
                break
            of.append(word)
            if halves[-1][n + 1:n + 2] != ["::"]:
                break
        if not of:
            return "impl"
        if len(halves) == 2:
            self.traits.append((path, of, i, self.test, paths_of(halves[0])))
        if len(halves) == 1:
            self.inherent.append((path, of, i, self.test))
            while words[k] != "{":
                k = self.closes[k] + 1 if words[k] in CLOSED_BY else k + 1
            k += 1
            while k < stop - 1 and not self.test:
                k, _, _ = self._attributes(k)
                if k >= stop - 1:
                    break
                after, seen = self._visibility(k, path)
                declares = self._declared(after)
                if words[declares] in ("fn", "const", "type"):
                    self.members.append((path, of[-1], words[declares + 1], declares, seen, words[declares] == "fn"))
                k = max(self._end(declares, stop - 1, words[declares] == "fn"), k + 1)
        return of[-1]

    def _past_angles(self, i):
        depth = 0
        while True:
            word = self.words[i]
            if word == "<":
                depth += 1
            elif word == ">" and self.words[i - 1] not in ("-", "="):
                depth -= 1
                if depth == 0:
                    return i + 1
            i += 1

    def _refer(self, module, item, kind, path, at):
        self.references.append(Reference(module, item, kind, path, at, self.test))

    def _body(self, i, end, module, item):
        """Records every path the item writes, the imports of the blocks around it applied."""
        words, turns, start = self.words, self.turns, i
        scopes, scope_ends = [{}], []
        for turn in range(bisect_left(turns, i), bisect_left(turns, end)):
            at = turns[turn]
            if at < i:  # read with what stands before it
                continue
            word = words[at]
            if word == "#":
                if words[at + 1] == "[":
                    i, test, _ = self._attributes(at)
                    if test and not self.test:
                        stop = self._attributed(i, end)
                        self.test = True
                        self._body(i, stop, module, item)
                        self.test = False
                        i = stop
            elif word == "{":
                scopes.append({})
                scope_ends.append(self.closes[at])
            elif word == "}":
                if scope_ends and scope_ends[-1] == at:
                    scope_ends.pop()
                    scopes.pop()
            elif word == "use":
                if at > start and words[at - 1] in ("{", "}", ";", "]"):
                    i = self._end(at, end, False)
                    leaves = []
                    self._leaves(at + 1, i - 1, [], leaves)
                    for bound, path, leaf in leaves:
                        path = in_scope(scopes, path)
                        if bound != "*":
                            scopes[-1][bound] = path
                        self._refer(module, item, "use", path, leaf)
            elif word == ".":
                if at + 1 < end and is_ident(words[at + 1]):
                    called = words[at + 2:at + 3] in (["("], ["::"])
                    self.reached.setdefault(words[at + 1], []).append((module, at + 1, called, self.test))
                    i = at + 2
            elif word == "::":
                before = words[at - 1]
                if at > i and is_ident(before) and before not in BEFORE_A_PATH and words[at - 2] != "::":
                    path, i = self._path([before], at)
                    if len(path) > 1:
                        self._refer(module, item, "path", in_scope(scopes, path), at - 1)
                elif is_ident(words[at + 1]) and self._begins(at):
                    path, i = self._path([word, words[at + 1]], at + 2)
                    self._refer(module, item, "path", path, at)
            elif words[at + 1:at + 3] == ["!", "("] and is_literal(words[at + 3]):
                file = os.path.normpath(os.path.join(os.path.dirname(self.path), unquoted(words[at + 3])))
                self.compiled.append((file, at, self.test))
                i = at + 4

    def _path(self, path, i):
        """(the path goes on with the names behind each `::` from i, the index after it)."""
        words = self.words
        while words[i] == "::" and is_ident(words[i + 1]):
            path.append(words[i + 1])
            i += 2
        return path, i

    def _begins(self, i):
        """Whether the `::` at i begins a path, one that starts at a crate, and does not go on with the one before.

        Behind a `>` it is read as going on, as in `Vec::<u8>::new`."""
        before = self.words[i - 1]
        return before in BEFORE_A_PATH or not (is_ident(before) or before == ">")

    def _attributed(self, i, end):
        """The index after what an attribute inside a body is on: a statement, a field, an arm or a block."""
        while i < end:
            word = self.words[i]
            if word in (";", ","):
                return i + 1
            if word in CLOSED_BY:
                i = self.closes[i] + 1
                if word == "{":
                    return i
                continue
            if word in CLOSES:
                return i
            i += 1
        return end


def in_scope(scopes, path):
    """The path with its first name replaced by what the innermost block that imports it bound it to."""
    for scope in reversed(scopes):
        if path[0] in scope:
            return scope[path[0]] + path[1:]
    return path


class Crate:
    """The crate whose root module is the file at root."""

    def __init__(self, root):
        self.root = root
        self.modules, self.sources = {}, []
        base = os.path.dirname(root)
        waiting = [(root, (), False)]
        while waiting:
            path, module, test = waiting.pop()
            try:
                source = Source(path, module, test)
            except Unreadable as why:
                raise Unreadable(f"{path}: {why}") from None
            self.sources.append(source)
            self.modules.update(source.modules)
            for parent, name, placed, test in source.elsewhere:
                if placed is not None:
                    candidates = [os.path.normpath(os.path.join(os.path.dirname(path), placed))]
                else:
                    within = os.path.join(base, *parent)
                    candidates = [os.path.join(within, name + ".rs"), os.path.join(within, name, "mod.rs")]
                found = [c for c in candidates if os.path.exists(c)]
                if not found:
                    raise Unreadable(f"{path}: `mod {name};` has no file ({' or '.join(candidates)})")
                waiting.append((found[0], parent + (name,), test))

    def resolve(self, module, path, seen=frozenset()):
        """(module, item or None) a path written in the module means, or None for a name of another crate."""
        return self.followed(module, path, seen)[0]

    def followed(self, module, path, seen=frozenset(), through=None):
        """What a path means, as resolve answers, and the names it writes after the item it comes to.

        The imports of other modules it goes through are added to the list `through`, each (module, name)."""
        key = (module, tuple(path))
        if not path or path[0] == "::" or key in seen:
            return None, []
        seen = seen | {key}
        at, i = module, 0
        if path[0] in ("crate", "$crate"):
            at, i = (), 1
        elif path[0] == "self":
            i = 1
        while i < len(path) and path[i] == "super":
            at, i = at[:-1], i + 1
        rooted = i > 0
        while i < len(path):
            found = self._lookup(at, path[i], seen)
            held = self.modules.get(at)
            if (through is not None and rooted and at != module and held is not None
                    and path[i] in held.imports and path[i] not in held.children and path[i] not in held.items):
                through.append((at, path[i]))
            if found is None:
                # A name the build makes (`include!` of a generated file) is one of the module that includes it. One the
                # module imports from another crate is that crate's, and so is one of a module that gives another on whole.
                here = rooted and path[i] not in (held.imports if held else ()) and not self._gives_on(at)
                return ((at, path[i]) if here else None), []
            if found[1] is not None:
                return found, path[i + 1:]
            at, i, rooted = found[0], i + 1, True
        return (at, None), []

    def _lookup(self, module, name, seen):
        held = self.modules.get(module)
        if held is None:
            return None
        if name in held.children:
            return held.children[name], None
        if name in held.items:
            return module, name
        if name in held.imports:
            return self.resolve(module, held.imports[name], seen)
        for path in held.globs:
            found = self.resolve(module, path, seen)
            if found is not None and found[1] is None and (found[0], name) not in seen:
                found = self._lookup(found[0], name, seen | {(found[0], name)})
                if found is not None:
                    return found
        return None

    def _gives_on(self, module, seen=frozenset()):
        """Whether the module imports all of another crate's names by glob, or all of a module that does."""
        held = self.modules.get(module)
        if held is None or module in seen:
            return False
        for path in held.globs:
            found = self.resolve(module, path)
            if found is None or (found[1] is None and self._gives_on(found[0], seen | {module})):
                return True
        return False

    def references(self):
        """Each reference of the crate as (source, reference, (module, item or None)), names of other crates left out."""
        for source in self.sources:
            for reference in source.references:
                target = self.resolve(reference.module, reference.path)
                if target is not None:
                    yield source, reference, target
            # A type needs the crate that gives it methods as much as if it named it: rustc takes an inherent
            # `impl` in the type's own crate alone. So the reference is written the other way round.
            for module, path, at, test in source.inherent:
                target = self.resolve(module, path)
                if target is not None and target[1] is not None and target[0] != module:
                    yield source, Reference(target[0], target[1], "impl", None, at, test), (module, target[1])
            # And one crate or the other has to own the trait, the type, or a type the trait is given.
            for module, path, at, test, written in source.traits:
                target = self.resolve(module, path)
                if target is not None and target[1] is not None and target[0] != module:
                    through = tuple(t for t in (self.resolve(module, p) for p in written) if t is not None)
                    yield source, Reference(target[0], target[1], "impl", None, at, test, through), (module, target[1])


# What a word may hold that reads like something else: a comment in a comment, a quote and a bracket in a literal, a
# lifetime, a name spelled like a keyword, a range, which reaches nothing through a value, and a last line that is a
# comment.
CASE = """// crate::a
/* crate::b /* 'c " */ { */ fn r#type<'a>(x: &'a str) -> f64 { f('"', '\\'', b'{', b"\\"}", r##"}"# ("##); 1.5e3..=d::e }
#[path = "a.rs"] mod d; // crate::e"""
CASE_WORDS = ["fn", "type", "<", "'a", ">", "(", "x", ":", "&", "'a", "str", ")", "-", ">", "f64", "{", "f", "(",
              "'\"'", ",", "'\\''", ",", "b'{'", ",", 'b"\\"}"', ",", 'r##"}"# ("##', ")", ";", "1.5e3", "..=",
              "d", "::", "e", "}", "#", "[", "path", "=", '"a.rs"', "]", "mod", "d", ";"]
# What the expression cannot follow is said and never read as something else.
CASE_REFUSED = {
    "a comment nothing closes": "fn a() {} /* b",
    "a comment past the depth": "/* " * (NESTED + 2) + "*/ " * (NESTED + 2),
    "a raw string past the marks": "r" + "#" * (HASHES + 1) + '"a"' + "#" * (HASHES + 1),
}


def self_test():
    words = words_of(CASE)
    assert words == CASE_WORDS, words
    assert words_of("/* " * (NESTED + 1) + "*/ " * (NESTED + 1) + "a") == ["a"]
    assert words_of("r" + "#" * HASHES + '"a"' + "#" * HASHES) and words_of("") == [] == words_of("// a")
    for said, text in CASE_REFUSED.items():
        try:
            words = words_of(text)
        except Unreadable:
            continue
        raise AssertionError(f"{said}: {words}")
