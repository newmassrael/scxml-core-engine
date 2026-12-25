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

TOKEN = re.compile(
    r"""
    (?P<space>\s+)
  | (?P<line>//[^\n]*)
  | (?P<block>/\*)
  | (?P<raw>(?:b|c)?r(?P<hashes>\#*)".*?"(?P=hashes))
  | (?P<string>(?:b|c)?"(?:[^"\\]|\\.)*")
  | (?P<char>b?'(?:[^'\\\n]|\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]*\}|.))')
  | (?P<lifetime>'[A-Za-z_]\w*)
  | (?P<number>\d\w*(?:\.\d\w*)?)
  | (?P<ident>(?:r\#)?[A-Za-z_]\w*)
  | (?P<path>::)
  | (?P<mark>.)
    """,
    re.X | re.S,
)
COMMENT_EDGE = re.compile(r"/\*|\*/")
TEST_ONLY = re.compile(r"cfg\((all\()?(\w*[^)]*,)?test[,)]")
CLOSED_BY = {"(": ")", "[": "]", "{": "}"}
CLOSES = set(CLOSED_BY.values())
QUALIFIERS = {"pub", "async", "unsafe", "extern", "default", "const"}
# The words an expression or a type may stand after. A `::` behind any other word goes on with that word's path.
BEFORE_A_PATH = {"as", "break", "dyn", "else", "for", "if", "impl", "in", "match", "mut", "ref", "return", "where",
                 "while", "yield"}
# What a literal is read as: its text names nothing.
LITERAL = '""'
# The macros that compile a file in, by a path from the file that writes it.
COMPILES_IN = {"include", "include_bytes", "include_str"}


class Unreadable(Exception):
    """A source this reader cannot follow, with the file and the place."""


def tokens(text):
    """(texts, starts, ends): every token but white space and comments, each literal as LITERAL."""
    out, starts, ends = [], [], []
    at, size = 0, len(text)
    while at < size:
        found = TOKEN.match(text, at)
        kind, start, at = found.lastgroup, at, found.end()
        if kind in ("space", "line"):
            continue
        if kind == "block":
            depth = 1
            while depth:
                edge = COMMENT_EDGE.search(text, at)
                if edge is None:
                    raise Unreadable(f"the block comment opened at byte {start} is not closed")
                depth += 1 if edge.group() == "/*" else -1
                at = edge.end()
            continue
        word = found.group()
        if kind in ("string", "raw", "char"):
            word = LITERAL
        elif word.startswith("r#"):
            word = word[2:]
        out.append(word)
        starts.append(start)
        ends.append(at)
    starts.append(size)
    return out, starts, ends


def groups(words):
    """The index of the token that closes the group each opening token opens."""
    closes, open_at = {}, []
    for i, word in enumerate(words):
        if word in CLOSED_BY:
            open_at.append(i)
        elif word in CLOSES:
            if not open_at or CLOSED_BY[words[open_at[-1]]] != word:
                raise Unreadable(f"token {i} ({word}) closes no group")
            closes[open_at.pop()] = i
    if open_at:
        raise Unreadable(f"token {open_at[-1]} opens a group nothing closes")
    return closes


def is_ident(word):
    return word[0].isalpha() or word[0] == "_"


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
        self.at = {}        # an item or a child module -> where its declaration starts
        self.tests = set()  # the items and child modules only a test build has
        self.imports = {}   # name -> the path it is bound to
        self.given = set()  # the imports declared `pub`, and so names of the module to any other crate
        self.bound = {}     # an import's name -> where it is written
        self.globs = []     # the paths imported by glob
        self.code = 0       # bytes of its items outside tests, without comments and white space


class Reference:
    """A path an item writes, or a type an `impl` block gives methods to."""

    __slots__ = ("module", "item", "kind", "path", "at", "test", "through")

    def __init__(self, module, item, kind, path, at, test, through=None):
        self.module, self.item, self.kind = module, item, kind
        self.path, self.at, self.test = path, at, test
        # Of an `impl` of a trait: the trait and the types it is given that this crate holds, each (module, item).
        self.through = through


class Source:
    """What one file holds, before a path it writes is followed."""

    def __init__(self, path, module, test):
        self.path = path
        with open(path, encoding="utf-8") as text:
            self.text = text.read()
        self.words, self.starts, self.ends = tokens(self.text)
        self.closes = groups(self.words)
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

    def line(self, at):
        return self.text.count("\n", 0, at) + 1

    def _attributes(self, i):
        """(the index after the attributes at i, whether they keep what follows to a test, its `#[path]`)."""
        test, placed = False, None
        while i < len(self.words) and self.words[i] == "#":
            opens = i + 2 if self.words[i + 1] == "!" else i + 1
            if self.words[opens] != "[":
                break
            end = self.closes[opens]
            body = "".join(self.words[opens + 1:end])
            if body == "test" or TEST_ONLY.match(body):
                test = True
            if body == "path=" + LITERAL:
                quoted = self.text[self.starts[end - 1]:self.ends[end - 1]]
                placed = quoted[quoted.index('"') + 1:quoted.rindex('"')]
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
            k += 2 if words[k + 1] == LITERAL else 1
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
        """The leaves of a `use` tree, each (the name it binds or '*', the path, where it is written)."""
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
                out.append(("*", path, self.starts[last]))
                return
            if word == "as":
                if path[-1] == "self":
                    path = path[:-1]
                out.append((self.words[i + 1], path, self.starts[last]))
                return
            if word != "::":
                path.append(word)
                last = i
            i += 1
        if path and path[-1] == "self":
            path = path[:-1]
        if path:
            out.append((path[-1], path, self.starts[last]))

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
                module.at.setdefault(name, self.starts[i])
                if self.test:
                    module.tests.add(name)
            if public and word == "mod":
                module.open.add(name)
            elif public and name in module.items:
                module.public.add(name)
            if word != "mod" and not self.test:
                module.code += sum(self.ends[x] - self.starts[x] for x in range(start, stop))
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
                self.members.append((module, name, self.words[k], self.starts[k], seen, False))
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
            self.traits.append((path, of, self.starts[i], self.test, paths_of(halves[0])))
        if len(halves) == 1:
            self.inherent.append((path, of, self.starts[i], self.test))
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
                    self.members.append((path, of[-1], words[declares + 1], self.starts[declares], seen,
                                         words[declares] == "fn"))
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
        words, start = self.words, i
        scopes, scope_ends = [{}], []
        while i < end:
            word = words[i]
            if word == "#" and i + 1 < end and words[i + 1] == "[":
                after, test, _ = self._attributes(i)
                if test and not self.test:
                    stop = self._attributed(after, end)
                    self.test = True
                    self._body(after, stop, module, item)
                    self.test = False
                    after = stop
                i = after
            elif word == "{":
                scopes.append({})
                scope_ends.append(self.closes[i])
                i += 1
            elif word == "}":
                if scope_ends and scope_ends[-1] == i:
                    scope_ends.pop()
                    scopes.pop()
                i += 1
            elif word == "use" and i > start and words[i - 1] in ("{", "}", ";", "]"):
                stop = self._end(i, end, False)
                leaves = []
                self._leaves(i + 1, stop - 1, [], leaves)
                for bound, path, at in leaves:
                    path = in_scope(scopes, path)
                    if bound != "*":
                        scopes[-1][bound] = path
                    self._refer(module, item, "use", path, at)
                i = stop
            elif word == "." and i + 1 < end and is_ident(words[i + 1]):
                called = words[i + 2:i + 3] in (["("], ["::"])
                self.reached.setdefault(words[i + 1], []).append((module, self.starts[i + 1], called, self.test))
                i += 2
            elif word in COMPILES_IN and words[i + 1:i + 4] == ["!", "(", LITERAL]:
                quoted = self.text[self.starts[i + 3]:self.ends[i + 3]]
                named = quoted[quoted.index('"') + 1:quoted.rindex('"')]
                file = os.path.normpath(os.path.join(os.path.dirname(self.path), named))
                self.compiled.append((file, self.starts[i], self.test))
                i += 4
            elif word == "::" and is_ident(words[i + 1]) and self._begins(i):
                path, k = [word, words[i + 1]], i + 2
                while words[k] == "::" and is_ident(words[k + 1]):
                    path.append(words[k + 1])
                    k += 2
                self._refer(module, item, "path", path, self.starts[i])
                i = k
            elif (is_ident(word) and word not in BEFORE_A_PATH and words[i - 1] != "::"
                  and words[i + 1:i + 2] == ["::"]):
                path, k = [word], i + 1
                while words[k] == "::" and is_ident(words[k + 1]):
                    path.append(words[k + 1])
                    k += 2
                if len(path) > 1:
                    self._refer(module, item, "path", in_scope(scopes, path), self.starts[i])
                i = k
            else:
                i += 1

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
                # A name the build makes (`include!` of a generated file) is one of the module that includes it.
                return ((at, path[i]) if rooted else None), []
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
