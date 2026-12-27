// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a name of TTCN-3 is: which words are identifiers, and which of those the language keeps
//! for itself.
//!
//! The TTCN-3 export of `sce-build` refuses a name of a document that is no identifier or that the
//! language keeps (docs/SCE_TEST_PROFILE.md §9.5). A program that writes a TTCN-3 module of its own
//! against what the export wrote is held to the same words, and reads them here: this crate takes
//! nothing beside the standard library, so the program compiles no generator for a list.

/// Whether `name` is a TTCN-3 identifier: an ASCII letter, then ASCII
/// letters, digits and underscores (ES 201 873-1 Annex A).
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The words the export does not let a name take: the keywords of TTCN-3
/// (ES 201 873-1 V4.17.1 table A.3), the keywords of its extension packages
/// (table A.5, which -1 also forbids as identifiers), those of the
/// object-oriented package, and the names of its predefined functions
/// (table 15, which A.1.5.0 treats as reserved words). Wider than a tool needs
/// is safe: a refused name is renamed in its document once, and a name a tool
/// reserves and the export wrote would be a module that does not compile.
pub const RESERVED: &[&str] = &[
    // Keywords.
    "action",
    "activate",
    "address",
    "alive",
    "all",
    "alt",
    "altstep",
    "and",
    "and4b",
    "any",
    "anytype",
    "bitstring",
    "boolean",
    "break",
    "call",
    "case",
    "catch",
    "char",
    "charstring",
    "check",
    "clear",
    "complement",
    "component",
    "connect",
    "const",
    "continue",
    "control",
    "create",
    "deactivate",
    "decmatch",
    "default",
    "disconnect",
    "display",
    "do",
    "done",
    "else",
    "encode",
    "enumerated",
    "error",
    "except",
    "exception",
    "execute",
    "extends",
    "extension",
    "external",
    "fail",
    "false",
    "float",
    "for",
    "friend",
    "from",
    "function",
    "getcall",
    "getreply",
    "getverdict",
    "goto",
    "group",
    "halt",
    "hexstring",
    "if",
    "ifpresent",
    "import",
    "in",
    "inconc",
    "infinity",
    "inout",
    "integer",
    "interleave",
    "kill",
    "killed",
    "label",
    "language",
    "length",
    "log",
    "map",
    "match",
    "message",
    "mixed",
    "mod",
    "modifies",
    "module",
    "modulepar",
    "mtc",
    "noblock",
    "none",
    "not",
    "not4b",
    "not_a_number",
    "nowait",
    "null",
    "objid",
    "octetstring",
    "of",
    "omit",
    "on",
    "optional",
    "or",
    "or4b",
    "out",
    "override",
    "param",
    "pass",
    "pattern",
    "permutation",
    "port",
    "present",
    "private",
    "procedure",
    "public",
    "raise",
    "read",
    "receive",
    "record",
    "recursive",
    "rem",
    "repeat",
    "reply",
    "return",
    "running",
    "runs",
    "select",
    "self",
    "send",
    "sender",
    "set",
    "setencode",
    "setverdict",
    "signature",
    "start",
    "stop",
    "subset",
    "superset",
    "system",
    "template",
    "testcase",
    "timeout",
    "timer",
    "to",
    "trigger",
    "true",
    "type",
    "union",
    "universal",
    "unmap",
    "value",
    "valueof",
    "var",
    "variant",
    "verdicttype",
    "while",
    "with",
    "xor",
    "xor4b",
    // The keywords of the extension packages (-1 table A.5).
    "apply",
    "assert",
    "at",
    "configuration",
    "conjunct",
    "cont",
    "delta",
    "disjunct",
    "duration",
    "finished",
    "history",
    "implies",
    "inv",
    "mode",
    "notinv",
    "now",
    "object",
    "onentry",
    "onexit",
    "par",
    "prev",
    "realtime",
    "seq",
    "setstate",
    "static",
    "stepsize",
    "stream",
    "timestamp",
    "until",
    "values",
    "wait",
    // The object-oriented package's (ES 203 790), beyond table A.5.
    "class",
    "finally",
    "super",
    "this",
    // The predefined functions.
    "any2unistr",
    "bit2hex",
    "bit2int",
    "bit2oct",
    "bit2str",
    "char2int",
    "char2oct",
    "decvalue",
    "decvalue_o",
    "decvalue_unichar",
    "encvalue",
    "encvalue_o",
    "encvalue_unichar",
    "enum2int",
    "float2int",
    "get_stringencoding",
    "hex2bit",
    "hex2int",
    "hex2oct",
    "hex2str",
    "hostid",
    "int2bit",
    "int2char",
    "int2enum",
    "int2float",
    "int2hex",
    "int2oct",
    "int2str",
    "int2unichar",
    "isbound",
    "ischosen",
    "ispresent",
    "istemplatekind",
    "isvalue",
    "lengthof",
    "oct2bit",
    "oct2char",
    "oct2hex",
    "oct2int",
    "oct2str",
    "oct2unichar",
    "regexp",
    "remove_bom",
    "replace",
    "rnd",
    "sizeof",
    "sizeoftype",
    "str2float",
    "str2hex",
    "str2int",
    "str2oct",
    "substr",
    "testcasename",
    "unichar2int",
    "unichar2oct",
];

/// Whether `name` is a word the export does not let a name take
/// ([`RESERVED`]).
pub fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_is_a_letter_then_letters_digits_and_underscores() {
        for name in ["a", "job_status", "Job2", "x_1_"] {
            assert!(is_identifier(name), "{name}");
        }
        for name in ["", "_job", "2nd", "job-status", "job.status", "caf\u{e9}"] {
            assert!(!is_identifier(name), "{name}");
        }
    }

    /// Every reserved word is an identifier, so the two refusals never
    /// overlap, and none is listed twice.
    #[test]
    fn every_reserved_word_is_an_identifier_listed_once() {
        let mut seen = std::collections::BTreeSet::new();
        for word in RESERVED {
            assert!(is_identifier(word), "{word}");
            assert!(seen.insert(*word), "{word} is listed twice");
        }
        for word in [
            "error", "pass", "timeout", "value", "lengthof", "now", "values", "mode", "static",
            "class",
        ] {
            assert!(is_reserved(word), "{word}");
        }
        for word in ["job_status", "limit", "count", "tag", "note"] {
            assert!(!is_reserved(word), "{word}");
        }
    }
}
