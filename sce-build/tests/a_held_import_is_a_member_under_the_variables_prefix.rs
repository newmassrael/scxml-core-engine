// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The unit a procedure or a validator holds for a stateful `<sce:import>` (a
//! codec, a filter) is a member under the prefix a statechart's variable is
//! held under on the same backend (docs/adr/0213, D10): `v_<snake_case alias>`
//! in Rust, C++, C11 and Python, `v<PascalCase alias>` in Kotlin, Go and Swift,
//! read through the object that holds it.
//!
//! Before, the member was the alias itself (Rust, Python, Kotlin, Swift), the
//! alias in PascalCase (Go) or the alias and a `_` (C++, C11), beside the
//! members the template and the runtime's base declare: an alias `doneData`
//! was a second `doneData_` of a C++ procedure and a field beside the method
//! `DoneData` of a Go one, an alias `service_handler` a second field of a Rust
//! one, and Swift refused an alias named for a member of the class.
//!
//! Where a host named the unit by its alias (a Rust struct's public field, a
//! Python attribute, the exported field of a Go validator), it reads it by a
//! reader of that name, written where the type has nothing of the name
//! (D1 form 3).
//!
//! The last tests give the alias of a catalog procedure and of a catalog
//! validator every name the backend's own template writes. Each is refused
//! where the document is read, or generates the code of the catalog
//! document with the member (and the two names C11 and Swift build from an
//! alias) exchanged and no other name moved, and a reader only where no
//! function of the generated type has its name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use regex::Regex;
use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::generator::procedure_member;
use sce_build::generator::Language;
use sce_build::reader_names::{code_only, Case};
use sce_build::template_lexing::{classify, classify_template, Syntax};
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn resources() -> PathBuf {
    repository().join("tests/forge/resources")
}

/// The catalog document `fixture`, as written.
fn document(fixture: &str) -> String {
    let path = resources().join(format!("{fixture}.scxml"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// Everything `language` generates for `text`, a document of the catalog
/// document `fixture` with its imports resolved beside the catalog's, or the
/// code of the refusal the document is given.
fn generate(text: &str, fixture: &str, language: Language) -> Result<String, &'static str> {
    let options = ForgeCompileOptions {
        // A Go document is generated into a module.
        go_module_prefix: Some("github.com/test/held".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(fixture),
        language,
        &resources(),
        &options,
    )
    .map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, code)| code)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|refusal| refusal.error.to_diagnostics()[0].code.as_str())
}

/// The code `language` generates for the catalog document `fixture`.
fn generated(fixture: &str, language: Language) -> String {
    generate(&document(fixture), fixture, language)
        .unwrap_or_else(|code| panic!("{fixture} is refused for {language:?}: {code}"))
}

/// `text` with the alias `from` of its import written `to`: where the import
/// declares it, and where an expression reads a member of the unit.
fn with_alias(text: &str, from: &str, to: &str) -> String {
    let declared = format!("as=\"{from}\"");
    assert!(text.contains(&declared), "no import is `{from}`:\n{text}");
    let read = Regex::new(&format!(r"\b{}\.", regex::escape(from))).expect("an alias is a pattern");
    assert!(read.is_match(text), "no expression reads `{from}`:\n{text}");
    read.replace_all(
        &text.replace(&declared, &format!("as=\"{to}\"")),
        |_: &regex::Captures| format!("{to}."),
    )
    .into_owned()
}

fn assert_holds(code: &str, fragments: &[&str], language: Language) {
    for fragment in fragments {
        assert!(
            code.contains(fragment),
            "{language:?}: `{fragment}` is missing:\n{code}"
        );
    }
}

fn assert_holds_none(code: &str, fragments: &[&str], language: Language) {
    for fragment in fragments {
        assert!(
            !code.contains(fragment),
            "{language:?}: `{fragment}` is still written:\n{code}"
        );
    }
}

/// What each backend writes for the codec `frame` a procedure holds, sets a
/// field of and sends the bytes of, and what it wrote before. Turns red where
/// `resolve_single_import` names the member another way on a backend, or where
/// a read, a call or an assign of the unit is written past `held_import`.
#[test]
fn a_procedure_holds_the_unit_of_a_codec_under_the_prefix_on_every_backend() {
    let fixture = "crossfile_procedure_codec_mutate";
    let held: [(Language, &[&str], &[&str]); 7] = [
        (
            Language::Rust,
            &[
                "    v_frame: CodecSimpleFrame,\n",
                "v_frame: CodecSimpleFrame::new(),",
                "payload: Some(self.v_frame.encode_to_vec()),",
                "self.v_frame.msg_id = self.v_msg_id;",
            ],
            &["pub frame:", "self.frame."],
        ),
        (
            Language::Cpp,
            &[
                "::SCE::Generated::CodecSimpleFrame::CodecSimpleFrame v_frame{};",
                "req.payload = this->v_frame.encode_to_vec();",
                "this->v_frame = ::SCE::Generated::CodecSimpleFrame::CodecSimpleFrame(v_msg_id, this->v_frame.length(), this->v_frame.payload());",
            ],
            &["frame_"],
        ),
        (
            Language::Kotlin,
            &[
                "private val vFrame: CodecSimpleFrame = CodecSimpleFrame()",
                "payload = this.vFrame.encodeToByteArray(),",
                "this.vFrame.msgId = vMsgId",
            ],
            &["private val frame", "payload = frame.", " frame.msgId"],
        ),
        (
            Language::Go,
            &[
                "\tvFrame codec_simple_frame.CodecSimpleFrame\n",
                "Payload: p.vFrame.EncodeToBytes(),",
                "p.vFrame = codec_simple_frame.MakeCodecSimpleFrame(p.vMsgId, p.vFrame.Length(), p.vFrame.Payload())",
            ],
            &["p.Frame", "\tFrame "],
        ),
        (
            Language::Python,
            &[
                "self.v_frame: CodecSimpleFrame = CodecSimpleFrame()",
                "payload=self.v_frame.encode_to_bytes(),",
                "self.v_frame.msg_id = self.v_msg_id",
            ],
            &["self.frame"],
        ),
        (
            Language::C11,
            &[
                "codec_simple_frame_t v_frame;",
                "crossfile_procedure_codec_mutate__frame_encode(&_st->v_frame);",
                "_st->v_frame.msg_id = _st->v_msg_id;",
            ],
            &["frame_;", "_st->frame_"],
        ),
        (
            Language::Swift,
            &[
                "private var vFrame = CodecSimpleFrame()",
                "encodeToBytes { try vFrame.encode(into: &$0) }",
                "payload: sceEncodeFrame())",
                "self.vFrame.msgId = vMsgId",
            ],
            &["private var frame", "try frame.", " frame.msgId"],
        ),
    ];
    for (language, written, gone) in held {
        let code = generated(fixture, language);
        assert_holds(&code, written, language);
        assert_holds_none(&code, gone, language);
    }
}

/// The same for the filter `smoother` a procedure asks for its next sample.
/// Turns red where a method of a held unit is called past `held_import`.
#[test]
fn a_procedure_holds_the_unit_of_a_filter_under_the_prefix_on_every_backend() {
    let fixture = "crossfile_procedure_filter";
    let held: [(Language, &[&str]); 7] = [
        (
            Language::Rust,
            &[
                "    v_smoother: FilterLowPass,\n",
                "self.v_smoothed = self.v_smoother.update(self.v_raw_sample);",
            ],
        ),
        (
            Language::Cpp,
            &[
                "::SCE::Generated::FilterLowPass::FilterLowPass v_smoother{};",
                "v_smoothed = this->v_smoother.update(v_raw_sample);",
            ],
        ),
        (
            Language::Kotlin,
            &[
                "private val vSmoother: FilterLowPass = FilterLowPass()",
                "vSmoothed = this.vSmoother.update(vRawSample)",
            ],
        ),
        (
            Language::Go,
            &[
                "\tvSmoother filter_low_pass.FilterLowPass\n",
                "vSmoother: *filter_low_pass.NewFilterLowPass(),",
                "p.vSmoothed = p.vSmoother.Update(p.vRawSample)",
            ],
        ),
        (
            Language::Python,
            &[
                "self.v_smoother: FilterLowPass = FilterLowPass()",
                "self.v_smoothed = self.v_smoother.update(self.v_raw_sample)",
            ],
        ),
        (
            Language::C11,
            &[
                "filter_low_pass_t v_smoother;",
                "_st->v_smoothed = filter_low_pass_update(&_st->v_smoother, _st->v_raw_sample);",
            ],
        ),
        (
            Language::Swift,
            &[
                "private let vSmoother = FilterLowPass()",
                "vSmoothed = self.vSmoother.update(vRawSample)",
            ],
        ),
    ];
    for (language, written) in held {
        let code = generated(fixture, language);
        assert_holds(&code, written, language);
        assert_holds_none(
            &code,
            &["smoother_", "p.Smoother", "self.smoother", " smoother."],
            language,
        );
    }
}

/// What each backend writes for the codec and the filter a validator holds.
/// Turns red where `render_validator` reads a held unit past `held_import`:
/// by the member alone (C++, Kotlin, Swift) or by the alias.
#[test]
fn a_validator_holds_the_unit_of_an_import_under_the_prefix_on_every_backend() {
    let held: [(Language, &[&str], &[&str]); 7] = [
        (
            Language::Rust,
            &[
                "    v_frame: CodecSimpleFrame,\n",
                "if !(self.v_frame.msg_id == msg_id && self.v_frame.payload == payload) {",
            ],
            &["if !(self.v_smoother.update(raw_sample) < threshold) {"],
        ),
        (
            Language::Cpp,
            &[
                "::SCE::Generated::CodecSimpleFrame::CodecSimpleFrame v_frame{};",
                // docs/adr/0236, D1: a comparison of two narrow integers is made in
                // the type it is done in, and each operand of `&&` is grouped.
                "if (!((static_cast<std::uint32_t>(this->v_frame.msgId()) == \
                 static_cast<std::uint32_t>(msgId)) && \
                 (static_cast<std::uint32_t>(this->v_frame.payload()) == \
                 static_cast<std::uint32_t>(payload))))",
            ],
            &["if (!(this->v_smoother.update(rawSample) < threshold))"],
        ),
        (
            Language::Kotlin,
            &[
                "private val vFrame: CodecSimpleFrame = CodecSimpleFrame()",
                "if (!(this.vFrame.msgId == msgId && this.vFrame.payload == payload))",
            ],
            &["if (!(this.vSmoother.update(rawSample) < threshold))"],
        ),
        (
            Language::Go,
            &[
                "\tvFrame codec_simple_frame.CodecSimpleFrame\n",
                "if !(sceSelf.vFrame.MsgId() == msgId && sceSelf.vFrame.Payload() == payload) {",
            ],
            &[
                "vSmoother: *filter_low_pass.NewFilterLowPass(),",
                "if !(sceSelf.vSmoother.Update(rawSample) < threshold) {",
            ],
        ),
        (
            Language::Python,
            &[
                "self.v_frame: CodecSimpleFrame = CodecSimpleFrame()",
                "if not (self.v_frame.msg_id == msg_id and self.v_frame.payload == payload):",
            ],
            &["if not (self.v_smoother.update(raw_sample) < threshold):"],
        ),
        (
            Language::C11,
            &[
                "codec_simple_frame_t v_frame;",
                "if (!(_st->v_frame.msg_id == msg_id && _st->v_frame.payload == payload))",
            ],
            &["if (!(filter_low_pass_update(&_st->v_smoother, raw_sample) < threshold))"],
        ),
        (
            Language::Swift,
            &[
                "private let vFrame = CodecSimpleFrame()",
                "if !(self.vFrame.msgId == msgId && self.vFrame.payload == payload) {",
            ],
            &["if !(self.vSmoother.update(rawSample) < threshold) {"],
        ),
    ];
    for (language, codec, filter) in held {
        let code = generated("crossfile_validator_codec", language);
        assert_holds(&code, codec, language);
        assert_holds_none(
            &code,
            // `frame_t` is the codec's own type in C11.
            &[
                "frame_{",
                "frame_.",
                "frame_;",
                "sceSelf.Frame",
                "self.frame",
                "(frame.",
            ],
            language,
        );
        let code = generated("crossfile_validator_filter", language);
        assert_holds(&code, filter, language);
        assert_holds_none(
            &code,
            &[
                "smoother_",
                "sceSelf.Smoother",
                "self.smoother",
                "(smoother.",
            ],
            language,
        );
    }
}

/// A validator's `validate` takes the document's inputs under the names the
/// document gave them, and an input may be spelled as the member a unit is
/// held in. Turns red where a backend whose method reads a member without
/// its holder (C++, Kotlin, Swift) writes the member bare, which is the
/// parameter there.
#[test]
fn an_input_spelled_as_the_member_of_a_held_unit_is_read_as_the_input() {
    let fixture = "crossfile_validator_codec";
    let text = document(fixture);
    for (language, read) in [
        (Language::Rust, "self.v_frame.msg_id == v_frame"),
        (
            Language::Cpp,
            "static_cast<std::uint32_t>(this->v_frame.msgId()) == \
             static_cast<std::uint32_t>(v_frame)",
        ),
        (Language::Python, "self.v_frame.msg_id == v_frame"),
        (Language::C11, "_st->v_frame.msg_id == v_frame"),
        (Language::Kotlin, "this.vFrame.msgId == vFrame"),
        (Language::Go, "sceSelf.vFrame.MsgId() == vFrame"),
        (Language::Swift, "self.vFrame.msgId == vFrame"),
    ] {
        let input = procedure_member("frame", language);
        let (declared, read_as) = ("id=\"msgId\"", "=== msgId");
        assert!(
            text.contains(declared) && text.contains(read_as),
            "{fixture} no longer declares and reads `msgId`"
        );
        let renamed = text
            .replace(declared, &format!("id=\"{input}\""))
            .replace(read_as, &format!("=== {input}"));
        let code = generate(&renamed, fixture, language)
            .unwrap_or_else(|code| panic!("{language:?} refuses an input `{input}`: {code}"));
        assert_holds(&code, &[read], language);
    }
}

/// The generated text of each reader of a held unit, and the code without
/// them: the lines a template writes for one reader, found by the sentence its
/// comment ends with.
fn readers_and_the_rest(code: &str, language: Language) -> (Vec<String>, String) {
    const SAID: &str = "the document imports, which the";
    let lines: Vec<&str> = code.lines().collect();
    let mut readers = Vec::new();
    let mut rest: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let said = lines[at].contains(SAID);
        // Python says it inside the property, two lines in.
        let begins = match language {
            Language::Python => lines.get(at + 2).is_some_and(|line| line.contains(SAID)),
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::C11
            | Language::Swift => said,
        };
        if !begins {
            assert!(
                !said,
                "{language:?}: a reader is not where one is written:\n{code}"
            );
            rest.push(lines[at]);
            at += 1;
            continue;
        }
        let end = match language {
            Language::Python => at + 3,
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::C11
            | Language::Swift => {
                at + lines[at..]
                    .iter()
                    .position(|line| line.trim() == "}")
                    .unwrap_or_else(|| panic!("{language:?}: a reader does not end:\n{code}"))
            }
        };
        readers.push(lines[at..=end].join("\n"));
        at = end + 1;
    }
    (readers, rest.join("\n"))
}

/// How `language` declares the reader a host reads the unit `alias` by, on a
/// backend and a kind that write one; `None` where a host never named the unit
/// by its alias.
fn reader_of(alias: &str, validator: bool, language: Language) -> Option<String> {
    match language {
        Language::Rust => Some(format!("pub fn {alias}(&mut self) -> &mut ")),
        Language::Python => Some(format!("def {alias}(self) -> \"")),
        Language::Go if validator => Some(format!(") {}() *", Case::Pascal.spell(alias))),
        Language::Go | Language::Cpp | Language::Kotlin | Language::C11 | Language::Swift => None,
    }
}

/// A host reads the unit by its alias where it did: a Rust struct and a
/// Python class of either kind, and a Go validator. Turns red where a reader
/// is not written for an alias the type has nothing of, where it answers
/// another member, or where a backend that never gave a host the unit by its
/// alias writes one.
#[test]
fn a_host_reads_a_held_unit_by_its_alias_where_it_did_before() {
    for (fixture, validator) in [
        ("crossfile_procedure_codec_mutate", false),
        ("crossfile_validator_codec", true),
    ] {
        for &language in Language::ALL {
            let code = generated(fixture, language);
            let (readers, _) = readers_and_the_rest(&code, language);
            let Some(declared) = reader_of("frame", validator, language) else {
                assert!(readers.is_empty(), "{language:?}: {fixture}: {readers:?}");
                continue;
            };
            assert_eq!(readers.len(), 1, "{language:?}: {fixture}:\n{code}");
            let member = procedure_member("frame", language);
            assert!(
                readers[0].contains(&declared) && readers[0].contains(&member),
                "{language:?}: {fixture}: the reader is not `{declared}` over `{member}`: {}",
                readers[0]
            );
        }
    }
}

/// No reader is written under a name the generated type has for something
/// else: a function of a Rust struct, a setter the document names, a method
/// or an attribute of a Python class, the method of a Go validator. The
/// document is still generated, and reads the unit by its member. Turns red
/// where a reader is written beside the function of its name (a second
/// definition in Rust and Go, a replaced method in Python).
#[test]
fn no_reader_is_written_under_a_name_the_type_already_has() {
    let cases: [(&str, bool, Language, &[&str]); 5] = [
        (
            "crossfile_procedure_codec_mutate",
            false,
            Language::Rust,
            &["run_to_completion", "set_msg_id", "done_data", "is_final"],
        ),
        (
            "crossfile_validator_codec",
            true,
            Language::Rust,
            &["validate"],
        ),
        (
            "crossfile_procedure_codec_mutate",
            false,
            Language::Python,
            &[
                "run_to_completion",
                "set_service_handler",
                "set_msg_id",
                "_is_final",
                "_frame",
                "property",
                "v_msg_id",
            ],
        ),
        (
            "crossfile_validator_codec",
            true,
            Language::Python,
            &["validate", "_frame", "property"],
        ),
        (
            "crossfile_validator_codec",
            true,
            Language::Go,
            &["validate"],
        ),
    ];
    for (fixture, validator, language, taken) in cases {
        let text = document(fixture);
        for alias in taken {
            let code = generate(&with_alias(&text, "frame", alias), fixture, language)
                .unwrap_or_else(|code| panic!("{language:?} refuses the alias `{alias}`: {code}"));
            let (readers, _) = readers_and_the_rest(&code, language);
            assert!(
                readers.is_empty(),
                "{language:?}: {fixture}: a reader is written for `{alias}`: {readers:?}"
            );
            assert!(
                code.contains(&procedure_member(alias, language)),
                "{language:?}: {fixture}: `{alias}` is not held as a member:\n{code}"
            );
            let declared = reader_of(alias, validator, language).expect("a backend with readers");
            assert!(
                !code.contains(&declared),
                "{language:?}: {fixture}:\n{code}"
            );
        }
    }
}

/// The identifiers of `source` that are code, with how often each is
/// written: comments and literals are blanked first.
fn names_of(source: &str, syntax: Syntax) -> BTreeMap<String, usize> {
    let word = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
    let mut names = BTreeMap::new();
    for name in word.find_iter(&code_only(source, &classify(source, syntax))) {
        *names.entry(name.as_str().to_string()).or_default() += 1;
    }
    names
}

/// The names the runtime's base of a procedure or of a validator holds on
/// some backend, which the template of that backend need not write.
const NAMES_OF_THE_RUNTIME: &[&str] = &[
    "serviceHandler",
    "doneData",
    "pendingEventData",
    "runToCompletion",
    "setServiceHandler",
    "noneEvent",
    "isFinal",
    "handler",
    "sm",
    "state",
    "event",
    "policy",
    "p",
];

/// Every name an alias may be asked to take for `language`: each identifier
/// the backend's template of `kind` writes in its code (a `{{ … }}` is what
/// the document gives and is left out), the same without the underscores a
/// backend puts around a name of its own, and the runtime's.
fn names_to_take(kind: &str, language: Language) -> BTreeSet<String> {
    let directory = repository()
        .join("tools/codegen/templates/forge")
        .join(language.forge_template_subdir());
    let templates: Vec<PathBuf> = std::fs::read_dir(&directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&format!("{kind}.")))
        })
        .collect();
    assert_eq!(templates.len(), 1, "{language:?}: {templates:?}");
    let text = std::fs::read_to_string(&templates[0])
        .unwrap_or_else(|e| panic!("read {}: {e}", templates[0].display()));
    let code = code_only(
        &text,
        &classify_template(&text, Syntax::of_language(language)),
    );
    let tag = Regex::new(r"(?s)\{\{.*?\}\}|\{%.*?%\}").expect("a fixed pattern");
    let code = tag.replace_all(&code, " ");
    let word = Regex::new(r"[A-Za-z_][A-Za-z0-9_]*").expect("a fixed pattern");
    let mut names: BTreeSet<String> = NAMES_OF_THE_RUNTIME
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    for name in word.find_iter(&code) {
        names.insert(name.as_str().to_string());
        names.insert(name.as_str().trim_matches('_').to_string());
    }
    // `_event` is the document language's own name.
    names.retain(|name| !name.is_empty() && !name.starts_with("_event"));
    assert!(
        names.len() > NAMES_OF_THE_RUNTIME.len() + 5,
        "{language:?}: the {kind} template was not read: {names:?}"
    );
    names
}

/// What the generated code of the catalog document `fixture` spells from the
/// alias of a held unit besides its reader: the member, the method a Swift
/// procedure asks a codec for its bytes by, and the function a C11 procedure
/// wraps a codec's encode in.
fn spellings(alias: &str, fixture: &str, language: Language) -> Vec<String> {
    vec![
        procedure_member(alias, language),
        format!("sceEncode{}", Case::Pascal.spell(alias)),
        format!("{fixture}__{alias}_encode"),
    ]
}

/// Whether `code`, generated code without its readers, has a function or an
/// attribute named as the reader of `alias` would be.
fn the_type_has(alias: &str, code: &str, language: Language) -> bool {
    let pattern = match language {
        // A function of the module is no function of the type.
        Language::Rust => format!(r"(?m)^[ \t]+(?:pub )?fn {}\(", regex::escape(alias)),
        Language::Python => format!(r"(?m)^[ \t]+def {0}\(|\bself\.{0}\b", regex::escape(alias)),
        Language::Cpp | Language::Kotlin | Language::Go | Language::C11 | Language::Swift => {
            format!(r"\) {}\(", regex::escape(&Case::Pascal.spell(alias)))
        }
    };
    Regex::new(&pattern)
        .expect("a name is a pattern")
        .is_match(code)
}

/// The refusal of an expression that reads a word the expression language
/// keeps for a construct it does not take (`new`): the document's, whichever
/// backend is generated.
const KEPT_BY_THE_EXPRESSION_LANGUAGE: &str = "expression/unsupported-construct";

/// The catalog document `fixture` with the alias `from` of its import written
/// as each name of [`names_to_take`]: refused where the document is read (when
/// it is validated, or where an expression reads a word the expression
/// language keeps), or generated as the catalog document is with the
/// spellings of `from` exchanged for those of the name and every other name
/// written as often as before, and with a reader only where the generated
/// type has no function of the reader's name.
fn assert_an_alias_moves_only_its_own_spellings(
    fixture: &str,
    kind: &str,
    from: &str,
    language: Language,
) -> usize {
    let text = document(fixture);
    let syntax = Syntax::of_language(language);
    let validator = kind == "validator";
    let (_, base) = readers_and_the_rest(&generated(fixture, language), language);
    let base = names_of(&base, syntax);
    let of_from = spellings(from, fixture, language);
    assert!(
        base.contains_key(&of_from[0]),
        "{language:?}: {fixture} does not hold `{from}` as `{}`: {base:?}",
        of_from[0]
    );
    let mut generated_for = 0usize;
    let mut read_by_alias = 0usize;
    for to in names_to_take(kind, language) {
        let code = match generate(&with_alias(&text, from, &to), fixture, language) {
            Ok(code) => code,
            Err(code) => {
                assert!(
                    code.starts_with("validation/") || code == KEPT_BY_THE_EXPRESSION_LANGUAGE,
                    "{language:?}: the alias `{to}` of {fixture} is refused, and not as a \
                     name a document may not use: {code}"
                );
                continue;
            }
        };
        generated_for += 1;
        let (readers, rest) = readers_and_the_rest(&code, language);
        if let Some(declared) = reader_of(&to, validator, language) {
            match readers.as_slice() {
                [] => {}
                [reader] => {
                    read_by_alias += 1;
                    assert!(
                        reader.contains(&declared),
                        "{language:?}: the reader of `{to}` in {fixture} is not `{declared}`: \
                         {reader}"
                    );
                    assert!(
                        !the_type_has(&to, &rest, language),
                        "{language:?}: the reader of `{to}` in {fixture} is written beside \
                         a function of its name:\n{code}"
                    );
                }
                more => panic!("{language:?}: {fixture}: {more:?}"),
            }
        } else {
            assert!(readers.is_empty(), "{language:?}: {fixture}: {readers:?}");
        }
        let of_to = spellings(&to, fixture, language);
        let mut expected: BTreeMap<String, usize> = BTreeMap::new();
        for (name, count) in &base {
            let name = of_from
                .iter()
                .position(|spelled| spelled == name)
                .map_or(name, |at| &of_to[at]);
            *expected.entry(name.clone()).or_default() += count;
        }
        let got = names_of(&rest, syntax);
        let moved: Vec<String> = expected
            .keys()
            .chain(got.keys())
            .filter(|name| expected.get(*name) != got.get(*name))
            .map(|name| {
                format!(
                    "`{name}` {}x, expected {}x",
                    got.get(name).copied().unwrap_or(0),
                    expected.get(name).copied().unwrap_or(0)
                )
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert!(
            moved.is_empty(),
            "{language:?}: the alias `{to}` of {fixture} moves other names than its own \
             {of_to:?}: {moved:?}\n{code}"
        );
    }
    if reader_of(from, validator, language).is_some() {
        assert!(
            read_by_alias * 2 > generated_for,
            "{language:?}: {fixture}: {read_by_alias} of {generated_for} aliases have a reader"
        );
    }
    generated_for
}

/// The alias of a codec a procedure sets a field of and sends, and of a codec
/// a validator reads two fields of, each by every name of [`names_to_take`].
fn assert_every_name_the_templates_give_is_an_alias(language: Language) {
    let procedure = assert_an_alias_moves_only_its_own_spellings(
        "crossfile_procedure_codec_mutate",
        "procedure",
        "frame",
        language,
    );
    assert!(
        procedure > 20,
        "{language:?}: {procedure} aliases generated a procedure"
    );
    let validator = assert_an_alias_moves_only_its_own_spellings(
        "crossfile_validator_codec",
        "validator",
        "frame",
        language,
    );
    assert!(
        validator > 5,
        "{language:?}: {validator} aliases generated a validator"
    );
}

/// Turns red where a Rust unit spells an alias outside its member and its
/// reader: `service_handler` was a second field of the procedure.
#[test]
fn a_rust_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Rust);
}

/// Turns red where a C++ unit spells an alias outside its member:
/// `doneData` was a second `doneData_` of the procedure.
#[test]
fn a_cpp_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Cpp);
}

/// Turns red where a Kotlin unit spells an alias outside its property:
/// `doneData` hid the property of the procedure's base.
#[test]
fn a_kotlin_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Kotlin);
}

/// Turns red where a Go unit spells an alias outside its field and a
/// validator's reader: `doneData` was a field beside the method `DoneData`.
#[test]
fn a_go_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Go);
}

/// Turns red where a Python unit spells an alias outside its attribute and
/// its property: `_done_data` replaced the attribute of the procedure's base.
#[test]
fn a_python_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Python);
}

/// Turns red where a C11 unit spells an alias outside its member and the
/// function that wraps a codec's encode.
#[test]
fn a_c11_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::C11);
}

/// Turns red where a Swift unit spells an alias outside its property and the
/// method that asks a codec for its bytes: `doneData` was refused for this
/// backend alone.
#[test]
fn a_swift_unit_takes_every_name_its_templates_give_for_an_alias() {
    assert_every_name_the_templates_give_is_an_alias(Language::Swift);
}
