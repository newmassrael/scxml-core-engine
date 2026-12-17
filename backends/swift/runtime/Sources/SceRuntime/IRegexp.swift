// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A regular expression supplied at run time, checked where it enters (docs/adr/0149, D3).
//
// A value of `regexp[N]` is a text of at most N UTF-8 bytes that is an I-Regexp (RFC 9485)
// whose Thompson automaton has at most the build's `regexp_nfa_states` states. The automaton
// is counted from the text alone, without being built: one state per character, dot or class,
// one split per alternative, `?`, `*` and `+`, every counted repetition expanded, and one
// accepting state. A class is one state whatever its ranges, so the check reads no Unicode
// data, and a value made under one Unicode version is one under every later one.
//
// The reading and the count are sce-rust-regexp's `check` (`backends/rust/regexp`), the one
// every runtime's reader is held to by tests/json_text/payload_refusal.json. Matching a text
// against a value is the Rust lane's (docs/adr/0149, D6); this lane holds, receives, sends and
// saves one.

/// What the check of a regular expression found: the states of its automaton, or the
/// byte of the text where RFC 9485's grammar stops.
public enum IRegexpVerdict: Equatable {
    /// An I-Regexp whose automaton has this many states, the accepting state among them,
    /// held at the ceiling past it.
    case states(UInt64)
    /// No I-Regexp: the grammar stops at this byte of the text.
    case stop(Int)
}

/// The check of a regular expression supplied at run time.
public enum IRegexp {
    /// Where a count stops: past every bound a build names.
    static let ceiling: UInt64 = 1 << 62

    /// The General Category groups RFC 9485's IsCategory names, each to the second letters of
    /// its values.
    static let categories: [Character: String] = [
        "L": "lmotu", "M": "cen", "N": "dlo", "P": "cdefios", "Z": "lps", "S": "ckmo", "C": "cfno",
    ]

    /// The characters a SingleCharEsc names after its backslash.
    static let single = "()*+-.?[\\]^{|}nrt"

    static func add(_ a: UInt64, _ b: UInt64) -> UInt64 {
        a + b < ceiling ? a + b : ceiling
    }

    static func times(_ a: UInt64, _ b: UInt64) -> UInt64 {
        if a == 0 || b == 0 {
            return 0
        }
        return a > ceiling / b ? ceiling : add(a * b, 0)
    }

    /// Why a value of `verdict` is no value of a type whose automaton has at most `states`
    /// states, as a refusal says it after the value's path, and whether it is past that bound;
    /// nil for a value that is one.
    public static func why(_ verdict: IRegexpVerdict, states: Int) -> (sentence: String, pastStates: Bool)? {
        switch verdict {
        case .stop(let byte):
            return ("is no I-Regexp (RFC 9485): its grammar stops at byte \(byte)", false)
        case .states(let count):
            if states < 0 || count > UInt64(states) {
                return ("is a regular expression of \(count) states, past the \(states) its type holds", true)
            }
            return nil
        }
    }

    /// `text` read by RFC 9485's grammar (section 3), and its automaton's states counted.
    public static func check(_ text: String) -> IRegexpVerdict {
        var points: [UInt32] = []
        var starts: [Int] = []
        var byte = 0
        for scalar in text.unicodeScalars {
            points.append(scalar.value)
            starts.append(byte)
            byte += String(scalar).utf8.count
        }
        starts.append(byte)
        var reader = IRegexpReader(points: points)
        do throws(IRegexpStop) {
            return .states(try reader.read())
        } catch {
            return .stop(starts[error.at])
        }
    }
}

/// The grammar stops at the code point `at`.
struct IRegexpStop: Error {
    let at: Int
}

/// One group while it is open: the states of its alternatives read so far, and of its branch.
struct IRegexpGroup {
    var alternatives: UInt64?
    var branch: UInt64 = 0

    mutating func alternative() {
        alternatives = close()
        branch = 0
    }

    func close() -> UInt64 {
        guard let alternatives else {
            return branch
        }
        return IRegexp.add(IRegexp.add(alternatives, branch), 1)
    }
}

/// The code points of a text, and where the reading stands.
struct IRegexpReader {
    let points: [UInt32]
    var at = 0

    func has(_ ahead: Int = 0) -> Bool {
        at + ahead < points.count
    }

    func peek(_ ahead: Int = 0) -> UInt32? {
        has(ahead) ? points[at + ahead] : nil
    }

    func peekIs(_ want: Character, _ ahead: Int = 0) -> Bool {
        peek(ahead) == want.unicodeScalars.first?.value
    }

    static func character(_ point: UInt32) -> Character? {
        Unicode.Scalar(point).map(Character.init)
    }

    mutating func expect(_ want: Character) throws(IRegexpStop) {
        guard peekIs(want) else {
            throw IRegexpStop(at: at)
        }
        at += 1
    }

    /// A SingleCharEsc, from the character after its backslash.
    @discardableResult
    mutating func single() throws(IRegexpStop) -> UInt32 {
        guard let c = peek(), let named = Self.character(c), IRegexp.single.contains(named) else {
            throw IRegexpStop(at: at)
        }
        at += 1
        switch named {
        case "n": return 0x0A
        case "r": return 0x0D
        case "t": return 0x09
        default: return c
        }
    }

    /// A catEsc or complEsc, from its `p` or `P`.
    mutating func category() throws(IRegexpStop) {
        at += 1
        try expect("{")
        guard let major = peek().flatMap(Self.character), let minors = IRegexp.categories[major] else {
            throw IRegexpStop(at: at)
        }
        at += 1
        if !peekIs("}") {
            guard let minor = peek().flatMap(Self.character), minors.contains(minor) else {
                throw IRegexpStop(at: at)
            }
            at += 1
        }
        try expect("}")
    }

    /// An escape outside a class, from its backslash.
    mutating func escape() throws(IRegexpStop) {
        at += 1
        if peekIs("p") || peekIs("P") {
            try category()
        } else {
            try single()
        }
    }

    /// A CCchar: any character but `[`, `]`, `-` and the backslash, or a SingleCharEsc.
    mutating func classChar() throws(IRegexpStop) -> UInt32 {
        guard let c = peek(), !peekIs("["), !peekIs("]"), !peekIs("-") else {
            throw IRegexpStop(at: at)
        }
        at += 1
        if c == 0x5C {
            return try single()
        }
        return c
    }

    /// A charClassExpr, from its `[` to its `]`.
    mutating func classExpr() throws(IRegexpStop) {
        at += 1
        if peekIs("^") {
            at += 1
        }
        var items = 0
        if peekIs("-") {
            at += 1
            items += 1
        }
        while true {
            let from = at
            if peekIs("]") {
                if items == 0 {
                    throw IRegexpStop(at: from)
                }
                at += 1
                return
            }
            if peekIs("-") {
                // A hyphen that ends no range stands last.
                at += 1
                if !peekIs("]") {
                    throw IRegexpStop(at: at)
                }
            } else if peekIs("\\") && (peekIs("p", 1) || peekIs("P", 1)) {
                at += 1
                try category()
                items += 1
            } else {
                let first = try classChar()
                if peekIs("-") && has(1) && !peekIs("]", 1) {
                    at += 1
                    if try classChar() < first {
                        throw IRegexpStop(at: from)
                    }
                }
                items += 1
            }
        }
    }

    /// A QuantExact: its value, held at the ceiling past it, and its digits past any leading zero.
    mutating func count() throws(IRegexpStop) -> (UInt64, String) {
        let from = at
        var value: UInt64 = 0
        var digits = ""
        while let c = peek(), c >= 0x30, c <= 0x39 {
            value = IRegexp.add(IRegexp.times(value, 10), UInt64(c - 0x30))
            if !digits.isEmpty || c != 0x30 {
                digits.append(Character(Unicode.Scalar(UInt8(c))))
            }
            at += 1
        }
        if at == from {
            throw IRegexpStop(at: at)
        }
        return (value, digits)
    }

    /// The quantifier after an atom of `atom` states, and the states of the piece.
    mutating func piece(_ atom: UInt64) throws(IRegexpStop) -> UInt64 {
        let from = at
        if peekIs("*") || peekIs("+") || peekIs("?") {
            at += 1
            return atom == 0 ? 0 : IRegexp.add(atom, 1)
        }
        if !peekIs("{") {
            return atom
        }
        at += 1
        let (low, lowDigits) = try count()
        var high = low
        var highDigits = lowDigits
        var bounded = true
        if peekIs(",") {
            at += 1
            if peekIs("}") {
                bounded = false
            } else {
                (high, highDigits) = try count()
            }
        }
        try expect("}")
        let outOfOrder =
            highDigits.count < lowDigits.count || (highDigits.count == lowDigits.count && highDigits < lowDigits)
        if bounded && outOfOrder {
            throw IRegexpStop(at: from)
        }
        if atom == 0 {
            return 0
        }
        // Expanded: the least count of copies, then one optional copy for each more up to
        // the most, or one split that repeats the last copy where there is no most.
        let copies = bounded ? high : max(low, 1)
        if copies == 0 {
            return 0
        }
        return IRegexp.add(IRegexp.times(copies, atom), bounded ? high - low : 1)
    }

    /// The states of the automaton the text spells; a group is a frame of an explicit stack,
    /// not a call.
    mutating func read() throws(IRegexpStop) -> UInt64 {
        var frames: [IRegexpGroup] = []
        var group = IRegexpGroup()
        while has() {
            var atom: UInt64 = 1
            if peekIs("|") {
                at += 1
                group.alternative()
                continue
            }
            if peekIs("(") {
                at += 1
                frames.append(group)
                group = IRegexpGroup()
                continue
            }
            if peekIs(")") {
                guard let open = frames.popLast() else {
                    throw IRegexpStop(at: at)
                }
                at += 1
                atom = group.close()
                group = open
            } else if peekIs("*") || peekIs("+") || peekIs("?") || peekIs("{") || peekIs("]") || peekIs("}") {
                throw IRegexpStop(at: at)
            } else if peekIs("[") {
                try classExpr()
            } else if peekIs("\\") {
                try escape()
            } else {
                at += 1
            }
            group.branch = IRegexp.add(group.branch, try piece(atom))
        }
        if !frames.isEmpty {
            throw IRegexpStop(at: at)
        }
        return IRegexp.add(group.close(), 1)
    }
}
