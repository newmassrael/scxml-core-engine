// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Rust orders two texts whatever form each takes: a parameter (a `&str`), a
//! local (a `String`), a concatenation (the `String` `format!` answers), a
//! literal (a `&'static str`) and a bounded text a machine holds (a
//! `SceString`), under each of `<`, `<=`, `>`, `>=`, `===` and `!==`.
//!
//! What was wrong: Rust implements `PartialOrd` for `str` and for `String`
//! each against itself alone, and for `SceString` not at all, so
//! `identifier < above` (a parameter and a local) and
//! `identifier < word + '~'` (a parameter and a concatenation) were written as
//! `&str < String` and refused by rustc (E0308). Equality was never wrong:
//! `PartialEq` is implemented across every pair of them.
//!
//! * Each side of an ordering of two texts is read as a `&str`: a literal as
//!   the one it is, every other text sliced whole; equality is left as written.
//! * An algorithm that compares every pair of the four forms an algorithm's
//!   body reads under every operator is generated, compiled and run, and every
//!   comparison answers as Rust's own order of `str` answers it. It is clean
//!   under the lints a consumer denies on a panic-free path
//!   (`sce_build::rust_lint_policy`): a slice of the whole text cannot panic.
//! * A `SceString` is ordered where a machine reads the bounded text it holds;
//!   an algorithm reads a record's text field only as an operand of `===` or
//!   `!==` or lent whole, so its body orders none. Each comparison of all five
//!   forms is lowered as an expression, spliced into a program that holds each
//!   name in the type its form has, compiled and run.
//! * A conditional whose arms are texts of two forms is one Rust type wherever
//!   it is read as a value: an operand of `===` and `!==` on either side, a
//!   part of a concatenation, an argument of a `string` parameter, the value
//!   a local is assigned and the text an algorithm returns. Each pair of the
//!   four forms an algorithm's body reads is chosen in each of those places by
//!   generated algorithms, compiled and run under `flag` true and false; each
//!   pair of all five forms is chosen in each of those places and in the
//!   bounded text a machine writes, lowered, spliced, compiled and run.
//!   Before, `flag ? word : above` was `if flag { word } else { above }`, a
//!   `&str` arm beside a `String` one (E0308).
//! * A text of any form handed to a `string` parameter, a `&str`, is lent
//!   whole, in an expression and with `<sce:call>`. Before, a `String` local
//!   or a concatenation was handed as the `String` it is (E0308). Each pair of
//!   the four forms is handed to `probe_same` both ways, and each pair of the
//!   five to the spliced program's `same`, compiled and run.
//! * A conditional of byte strings written into a machine's bounded byte string
//!   is one `&[u8]`: each arm that stands in place lent, and where an arm is
//!   made where it is read (a call's `Vec<u8>`, the bytes of a joined text),
//!   the arms made owned and the whole lent. Before, each arm was lent, and a
//!   temporary of an arm was dropped while the arm's slice was still read
//!   (E0716). Each pair of five byte-string forms is chosen, lowered, spliced,
//!   compiled and run.
//! * A read of a transform's output is a call of the output's function, a
//!   `String` made where it is read, and a choice over it is made owned and
//!   lent whole. Before, the read was a rename's fragment, read as a place, so
//!   each arm was lent and the call's `String` was dropped while its slice was
//!   still read (E0716). The choice is read as an operand of `===` on each
//!   side and as a part of a concatenation by a generated transform, compiled
//!   and run under `flag` true and false.

use crate::common;

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use sce_build::forge::expr::{
    transpile_into, transpile_into_copied, transpile_into_owned, ExprTarget,
};
use sce_build::forge::types::{FuncSig, InferredType, TypeCtx};
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// The operators of the expression language that compare two values.
const OPERATORS: [&str; 6] = ["<", "<=", ">", ">=", "===", "!=="];

/// One form of a text: how an expression writes it, and the text it holds when
/// a program below runs, with `word` handed [`WORD`].
struct Form {
    written: &'static str,
    value: &'static str,
}

/// The parameter `word`, the local `above`, a concatenation and a literal:
/// `beta < rc < rc.1 < rc~`, so every operator answers both ways across the
/// pairs, and a form against itself is equal.
static FORMS: [Form; 4] = [
    Form {
        written: "word",
        value: "rc",
    },
    Form {
        written: "above",
        value: "beta",
    },
    Form {
        written: "(word + '~')",
        value: "rc~",
    },
    Form {
        written: "'rc.1'",
        value: "rc.1",
    },
];

/// A bounded text a machine holds, `field`, between `rc.1` and `rc~`.
static FIELD: Form = Form {
    written: "field",
    value: "rc.2",
};

/// What a program hands the parameter `word`.
const WORD: &str = "rc";

/// Whether `left op right` holds, as Rust's order of `str` answers it, which
/// for these ASCII texts is the order of ECMAScript's code units too.
fn holds(op: &str, left: &str, right: &str) -> bool {
    match op {
        "<" => left < right,
        "<=" => left <= right,
        ">" => left > right,
        ">=" => left >= right,
        "===" => left == right,
        "!==" => left != right,
        other => panic!("no operator {other}"),
    }
}

/// `text` as an attribute value writes it.
fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// One condition per ordered pair of `forms` and operator, which holds when the
/// comparison does not answer as [`holds`] does.
fn ordering_conditions(forms: &[&Form]) -> Vec<String> {
    let mut conditions = Vec::new();
    for left in forms {
        for right in forms {
            for op in OPERATORS {
                let written = format!("{} {op} {}", left.written, right.written);
                conditions.push(if holds(op, left.value, right.value) {
                    format!("!({written})")
                } else {
                    written
                });
            }
        }
    }
    conditions
}

/// One `<sce:if>` per condition, each returning its own number from `first`.
fn returns_where(conditions: &[String], first: usize) -> String {
    conditions
        .iter()
        .enumerate()
        .map(|(at, cond)| {
            format!(
                "    <sce:if cond=\"{}\"><sce:return expr=\"{}\"/></sce:if>\n",
                attribute(cond),
                first + at
            )
        })
        .collect()
}

/// An algorithm `name` that imports `imports`, takes `params`, returns
/// `returns`, and runs `body` after it declares the local `above`.
fn algorithm(name: &str, imports: &str, params: &str, returns: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
{imports}  <sce:signature>
{params}    <sce:return type="{returns}"/>
  </sce:signature>
  <sce:body>
    <sce:var name="above" type="string[16]" init="'beta'"/>
{body}  </sce:body>
</scxml>
"#
    )
}

/// The parameter `word`, as a signature declares it.
const WORD_PARAM: &str = "    <sce:param name=\"word\" type=\"string[256]\"/>\n";

/// The four forms of [`FORMS`] against each other: the number of the first
/// comparison that answers otherwise than [`holds`], or 0.
fn ordering() -> String {
    let forms: Vec<&Form> = FORMS.iter().collect();
    let body = returns_where(&ordering_conditions(&forms), 1) + "    <sce:return expr=\"0\"/>\n";
    algorithm("probe_order", "", WORD_PARAM, "uint8", &body)
}

/// The parameter `flag`, as a signature declares it.
const FLAG_PARAM: &str = "    <sce:param name=\"flag\" type=\"bool\"/>\n";

/// Every ordered pair of `forms`, a form with itself among them.
fn pairs<'f>(forms: &[&'f Form]) -> Vec<(&'f Form, &'f Form)> {
    forms
        .iter()
        .flat_map(|left| forms.iter().map(move |right| (*left, *right)))
        .collect()
}

/// `flag ? left : right`, as an expression writes it.
fn chosen(left: &Form, right: &Form) -> String {
    format!("(flag ? {} : {})", left.written, right.written)
}

/// The text [`chosen`] answers, as a conditional of the two literals.
fn wanted(left: &Form, right: &Form) -> String {
    format!("(flag ? '{}' : '{}')", left.value, right.value)
}

/// The conditions on the choice of `left` and `right` that hold when it is
/// read otherwise than as the text it answers: as an operand of `===` on the
/// left, of `!==` on the right, and as a part of a concatenation.
fn choice_conditions(left: &Form, right: &Form) -> Vec<String> {
    let (choice, want) = (chosen(left, right), wanted(left, right));
    vec![
        format!("!({choice} === {want})"),
        format!("{want} !== {choice}"),
        format!("!(({choice} + '|') === ({want} + '|'))"),
    ]
}

/// The four forms of [`FORMS`], each pair chosen by `flag`.
fn algorithm_pairs() -> Vec<(&'static Form, &'static Form)> {
    let forms: Vec<&Form> = FORMS.iter().collect();
    pairs(&forms)
}

/// Whether two texts are one: what an argument of a `string` parameter is
/// handed to. Each parameter takes 257 bytes, the most a form of [`FORMS`]
/// holds: `word + '~'`, a byte past the 256 of `word` ([`WORD_PARAM`]).
const SAME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_same" version="1.0">
  <sce:signature>
    <sce:param name="t" type="string[257]"/>
    <sce:param name="u" type="string[257]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="t === u"/>
  </sce:body>
</scxml>
"#;

/// The condition that holds when `left` and `right`, handed as they are to the
/// two `string` parameters of `same` (`probe_same` or the spliced program's
/// own), are judged otherwise than [`holds`] judges their `===`.
fn lent_to_same(left: &Form, right: &Form, same: &str) -> String {
    let call = format!("{same}({}, {})", left.written, right.written);
    if holds("===", left.value, right.value) {
        format!("!{call}")
    } else {
        call
    }
}

/// Each pair of [`algorithm_pairs`] chosen in every place an algorithm's body
/// reads a value but the return: the number of the first that answers
/// otherwise than the text chosen, or 0. Each pair is read by
/// [`choice_conditions`], assigned to the local `held`, which takes the 257
/// bytes a form can hold as a parameter of [`SAME`] does, and handed to
/// `probe_same` as an argument; and each form of the pair is handed as it is
/// to `probe_same`, in an expression and with `<sce:call>`.
fn picking() -> String {
    let mut body = String::from("    <sce:var name=\"held\" type=\"string[257]\" init=\"''\"/>\n");
    let mut number = 0;
    let mut wrong_where = |body: &mut String, cond: &str| {
        number += 1;
        body.push_str(&format!(
            "    <sce:if cond=\"{}\"><sce:return expr=\"{number}\"/></sce:if>\n",
            attribute(cond)
        ));
    };
    for (left, right) in algorithm_pairs() {
        let (choice, want) = (chosen(left, right), wanted(left, right));
        for cond in choice_conditions(left, right) {
            wrong_where(&mut body, &cond);
        }
        body.push_str(&format!(
            "    <sce:assign target=\"held\" expr=\"{}\"/>\n",
            attribute(&choice)
        ));
        wrong_where(&mut body, &format!("held !== {want}"));
        wrong_where(&mut body, &format!("!Same({choice}, {want})"));
        wrong_where(&mut body, &lent_to_same(left, right, "Same"));
        body.push_str(&format!(
            "    <sce:call target=\"Same\" args=\"{}, {}\"/>\n",
            attribute(left.written),
            attribute(right.written)
        ));
    }
    body.push_str("    <sce:return expr=\"0\"/>\n");
    algorithm(
        "probe_pick",
        "  <sce:import kind=\"algorithm\" src=\"probe_same.scxml\" as=\"Same\"/>\n",
        &format!("{WORD_PARAM}{FLAG_PARAM}"),
        "uint8",
        &body,
    )
}

/// The pair `k` of [`algorithm_pairs`] chosen by `flag` and returned, a
/// text of at most 16 bytes, written into the caller's destination.
fn choosing() -> String {
    let mut body = String::new();
    for (k, (left, right)) in algorithm_pairs().into_iter().enumerate() {
        body.push_str(&format!(
            "    <sce:if cond=\"k === {k}\"><sce:return expr=\"{}\"/></sce:if>\n",
            attribute(&chosen(left, right))
        ));
    }
    body.push_str("    <sce:return expr=\"''\"/>\n");
    algorithm(
        "probe_choose",
        "",
        &format!("{WORD_PARAM}{FLAG_PARAM}    <sce:param name=\"k\" type=\"uint8\"/>\n"),
        "string[16]",
        &body,
    )
}

/// A transform whose output `label` joins `~` to `word`, and whose output
/// `picked` reads a choice of `label` and a literal by `flag` as an operand of
/// `===` on the left and on the right and as a part of a concatenation: 0
/// where each read answers the text chosen, else the number of the first that
/// does not. A read of `label` is a call of its function, a `String` made
/// where it is read.
fn labelling() -> String {
    let choice = "(flag ? label : 'rc.1')";
    let want = "(flag ? 'rc~' : 'rc.1')";
    let reads = [
        format!("{choice} === {want}"),
        format!("{want} === {choice}"),
        format!("({choice} + '|') === ({want} + '|')"),
    ];
    let picked = reads
        .iter()
        .enumerate()
        .rev()
        .fold("0".to_string(), |rest, (at, read)| {
            format!("(!({read}) ? {} : {rest})", at + 1)
        });
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="probe_label">
  <datamodel>
    <data id="word" sce:type="string" sce:direction="in"/>
    <data id="flag" sce:type="bool" sce:direction="in"/>
    <data id="label" sce:type="string" sce:direction="out" expr="word + '~'"/>
    <data id="picked" sce:type="uint8" sce:direction="out" expr="{}"/>
  </datamodel>
</scxml>
"#,
        attribute(&picked)
    )
}

/// The function of the output `picked` of [`labelling`].
const PICKED: &str = "probe_label::compute_picked";

/// The documents of the generated crate, by their file names.
fn documents() -> Vec<(&'static str, String)> {
    vec![
        ("probe_order.scxml", ordering()),
        ("probe_same.scxml", SAME.to_string()),
        ("probe_pick.scxml", picking()),
        ("probe_choose.scxml", choosing()),
        ("probe_label.scxml", labelling()),
    ]
}

/// `documents` written into one directory, by their file names.
fn fixture(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

fn generated(path: &Path) -> GeneratedOutput {
    sce_build::compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{} does not generate: {}", path.display(), e.error))
}

/// The Rust unit of the document at `path`, named for its stem: its file name
/// and its text.
fn unit(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a utf-8 stem")
        .to_string();
    generated(path)
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem.as_str()))
        .unwrap_or_else(|| panic!("{}: no unit named for it", path.display()))
}

/// The public function a unit declares.
fn function_of(text: &str) -> String {
    text.lines()
        .find_map(|line| line.trim_start().strip_prefix("pub fn "))
        .and_then(|rest| rest.split(['<', '(']).next())
        .expect("the generated Rust declares a public function")
        .to_string()
}

/// The generated units of [`documents`] written as sibling modules of one
/// crate: its directory, the function each module declares, the declarations
/// of the modules, and every unit's text.
struct GeneratedCrate {
    dir: tempfile::TempDir,
    functions: HashMap<String, String>,
    modules: String,
    texts: String,
}

fn generated_crate() -> GeneratedCrate {
    let documents = documents();
    let sources = fixture(&documents);
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut functions = HashMap::new();
    let mut modules = String::new();
    let mut texts = String::new();
    for (name, _) in &documents {
        let (file, text) = unit(&sources.path().join(name));
        std::fs::write(dir.path().join(&file), &text).expect("write the unit");
        let module = file.trim_end_matches(".rs").to_string();
        modules.push_str(&format!("pub mod {module};\n"));
        functions.insert(module, function_of(&text));
        texts.push_str(&text);
    }
    GeneratedCrate {
        dir,
        functions,
        modules,
        texts,
    }
}

impl GeneratedCrate {
    /// `module::function` for the unit `module`.
    fn call(&self, module: &str) -> String {
        format!("{module}::{}", self.functions[module])
    }
}

/// The code of `source`, its comments left out, with every space removed so a
/// spelling is asked about and not the formatter's choice of spaces.
fn compact(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.chars().filter(|c| !c.is_whitespace()))
        .collect()
}

/// Each side of an ordering is read as a `&str`, and an equality is left as
/// written. Turns red where the ordering arm of `rust_emit_value`
/// (`sce-build/src/forge/expr.rs`) is taken out.
#[test]
fn every_ordering_of_two_texts_reads_each_side_as_a_str() {
    let dir = fixture(&[("probe_order.scxml", ordering())]);
    let (_, text) = unit(&dir.path().join("probe_order.scxml"));
    let code = compact(&text);
    for held in [
        // A parameter and a local.
        "&word[..]<&above[..]",
        // A parameter and a concatenation.
        "&word[..]<=&format!(\"{word}~\")[..]",
        // A local and a literal.
        "&above[..]>\"rc.1\"",
        // A literal and a concatenation.
        "\"rc.1\">=&format!(\"{word}~\")[..]",
        // Equality as written.
        "word==above",
        "above!=\"rc.1\"",
    ] {
        assert!(code.contains(held), "no `{held}` in the algorithm:\n{text}");
    }
    assert!(
        !code.contains("word<above") && !code.contains("word<format!"),
        "an ordering compares a `&str` with a `String`:\n{text}"
    );
}

/// A conditional of texts is one type in every place an algorithm reads it as
/// a value: each arm that stands in place is lent, and where an arm is a text
/// made where it is read, the arms are made owned and the whole is lent; a local
/// assigned one makes each arm owned. Turns red where the conditional-of-texts
/// arm of `rust_emit_value` (`sce-build/src/forge/expr.rs`) is taken out, or
/// where `emit_rust_lent_choice` lends an arm that is a temporary.
#[test]
fn every_conditional_of_two_texts_is_one_type_where_it_is_read() {
    let dir = fixture(&documents());
    let (_, text) = unit(&dir.path().join("probe_pick.scxml"));
    let code = compact(&text);
    for held in [
        // A parameter and a local, as an operand.
        "(ifflag{&word[..]}else{&above[..]})==ifflag{\"rc\"}else{\"beta\"}",
        // A parameter and a concatenation, made owned and lent whole.
        "&(ifflag{word.to_string()}else{format!(\"{word}~\")})[..]",
        // A local and a literal, as a part of a concatenation.
        "format!(\"{}|\",ifflag{&above[..]}else{\"rc.1\"})",
        // A local assigned the choice owns each arm.
        "held=ifflag{word.to_string()}else{above.to_string()};",
    ] {
        assert!(code.contains(held), "no `{held}` in the algorithm:\n{text}");
    }
    assert!(
        !code.contains("ifflag{word}else{above}"),
        "a conditional of a `&str` and a `String` is written as it stands:\n{text}"
    );
}

/// A text handed to a `string` parameter is lent whole, whatever form it takes,
/// in an expression and with `<sce:call>`: a `String` local or a concatenation
/// was handed as the `String` it is (E0308). Turns red where
/// `emit_rust_argument` or the `string` arm of `transpile_argument`
/// (`sce-build/src/forge/expr.rs`) hands the text as it is.
#[test]
fn every_text_is_lent_to_a_string_parameter() {
    let dir = fixture(&documents());
    let (_, text) = unit(&dir.path().join("probe_pick.scxml"));
    let code = compact(&text);
    for held in [
        // A local and a concatenation, in an expression and with `<sce:call>`.
        "(&above[..],&format!(\"{word}~\")[..])",
        // A parameter and a literal.
        "(&word[..],\"rc.1\")",
    ] {
        assert!(
            code.matches(held).count() >= 2,
            "`{held}` is not lent in both forms of the call:\n{text}"
        );
    }
    assert!(
        !code.contains("(above,"),
        "a `String` local is handed to a `&str` parameter as it is:\n{text}"
    );
}

/// A choice over a transform's output, whose read is a call of the output's
/// function, is made owned and lent whole where it is read as a value: an arm
/// that lent the call's `String` dropped it when the arm ended (E0716). Turns
/// red where `lower_output_reads` (`sce-build/src/forge/expr.rs`) is taken
/// out, or where `render_transform` lowers the read to a rename's fragment.
#[test]
fn a_choice_over_a_transforms_output_is_made_owned_and_lent_whole() {
    let dir = fixture(&[("probe_label.scxml", labelling())]);
    let (_, text) = unit(&dir.path().join("probe_label.scxml"));
    let code = compact(&text);
    let lent = "&(ifflag{compute_label(word,flag).to_string()}else{\"rc.1\".to_string()})[..]";
    assert_eq!(
        code.matches(lent).count(),
        3,
        "the choice is not made owned and lent whole where each read reads it:\n{text}"
    );
    assert!(
        !code.contains("&compute_label("),
        "an arm lends the `String` the call makes:\n{text}"
    );
}

/// What the program of the generated crate prints: the answer of each call
/// [`generated_program`] makes, separated by spaces.
fn expected_run() -> String {
    "0 0 0 0 0 0".to_string()
}

/// A program of the generated crate: it calls each algorithm and prints what it
/// answers. `probe_pick` is called under `flag` true and false; `probe_choose`
/// is called for each pair under each, and the program answers the number of
/// the first pair whose text is not the one chosen, or 0; the output `picked`
/// of `probe_label` is called under `flag` true and false.
fn generated_program(generated: &GeneratedCrate) -> String {
    let order = generated.call("probe_order");
    let pick = generated.call("probe_pick");
    let choose = generated.call("probe_choose");
    let wanted: String = algorithm_pairs()
        .iter()
        .map(|(left, right)| format!("({:?}, {:?}), ", left.value, right.value))
        .collect();
    format!(
        "{}\n\
         fn chosen_wrong() -> usize {{\n\
         \x20   let wanted: [(&str, &str); {pairs}] = [{wanted}];\n\
         \x20   for (k, (yes, no)) in wanted.iter().enumerate() {{\n\
         \x20       for (flag, want) in [(true, yes), (false, no)] {{\n\
         \x20           let mut out = ::sce_forge_runtime::portable::SceString::<16, ::sce_forge_runtime::portable::Inline>::new();\n\
         \x20           let at = u8::try_from(k).expect(\"a pair's number fits a byte\");\n\
         \x20           {choose}({WORD:?}, flag, at, &mut out).expect(\"the text fits\");\n\
         \x20           if out != *want {{\n\
         \x20               return k + 1;\n\
         \x20           }}\n\
         \x20       }}\n\
         \x20   }}\n\
         \x20   0\n\
         }}\n\
         fn main() {{\n\
         \x20   let said: Vec<String> = vec![\n\
         \x20       {order}({WORD:?}).to_string(),\n\
         \x20       {pick}({WORD:?}, true).to_string(),\n\
         \x20       {pick}({WORD:?}, false).to_string(),\n\
         \x20       chosen_wrong().to_string(),\n\
         \x20       {PICKED}({WORD:?}, true).to_string(),\n\
         \x20       {PICKED}({WORD:?}, false).to_string(),\n\
         \x20   ];\n\
         \x20   println!(\"{{}}\", said.join(\" \"));\n\
         }}\n",
        generated.modules,
        pairs = algorithm_pairs().len(),
    )
}

/// The algorithms are generated, compiled and run: every comparison of every
/// pair under every operator answers as Rust's own order of `str` does, and
/// every conditional of every pair is read as the text it chooses, in every
/// place it is read and returned, under `flag` true and false, so each call
/// answers 0 and not the number of the first case that did not.
#[test]
fn the_generated_rust_of_every_pair_compiles_and_answers_as_str_does() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run generated algorithms that read texts of every form",
    ) else {
        return;
    };
    let generated = generated_crate();
    let main = generated.dir.path().join("main.rs");
    std::fs::write(&main, generated_program(&generated)).expect("write the program");
    let printed = build_and_run(&rustc, &main, &generated.texts);
    assert_eq!(
        printed,
        expected_run(),
        "an algorithm answered otherwise than the order of str (the number it printed \
         is that of the first comparison that did)"
    );
}

/// Build the program `main` against the runtime crates a generated file names,
/// run it, and answer what it printed; `shown` is printed beside a failure.
fn build_and_run(rustc: &Path, main: &Path, shown: &str) -> String {
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let program = main.with_file_name("probe");
    let built = Command::new(rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the Rust does not compile:\n{}\n{shown}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "the program fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8_lossy(&ran.stdout).trim().to_string()
}

/// The generated crate under the lints a consumer denies on a panic-free path:
/// the slice of a whole text is no index that can fail. A probe that indexes an
/// array is refused first under the same flags, so a toolchain whose lints
/// judged nothing cannot pass the crate.
#[test]
fn the_generated_rust_is_clean_under_the_panic_free_lints() {
    use sce_build::rust_lint_policy::PANIC_FREE_LINTS;
    let Some(clippy) = sce_build::toolchain::locate("clippy-driver") else {
        sce_build::toolchain::skipped(
            "the_generated_rust_is_clean_under_the_panic_free_lints: clippy-driver not on PATH",
        );
        return;
    };
    let generated = generated_crate();
    let lib = generated.dir.path().join("lib.rs");
    std::fs::write(&lib, &generated.modules).expect("write the crate root");
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let out = generated.dir.path().join("out");
    let lint = |crate_name: &str, src: &Path| {
        let mut command = Command::new(&clippy);
        command
            .args(["--edition", "2021", "--crate-type", "rlib"])
            .args(["--crate-name", crate_name])
            .args(&flags);
        for name in PANIC_FREE_LINTS {
            command.args(["-D", name]);
        }
        command
            .arg("--out-dir")
            .arg(&out)
            .arg(src)
            .output()
            .expect("run clippy-driver")
    };

    let probe = generated.dir.path().join("probe.rs");
    std::fs::write(
        &probe,
        "pub fn at(table: &[u8; 4], i: usize) -> u8 {\n    table[i]\n}\n",
    )
    .expect("write the probe");
    let refused = lint("probe", &probe);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success()
            && (said.contains("indexing_slicing") || said.contains("indexing-slicing")),
        "clippy-driver let an array index through under -D clippy::indexing_slicing, \
         so a clean crate below would prove nothing.\nstderr:\n{said}",
    );

    let linted = lint("probe_texts", &lib);
    assert!(
        linted.status.success(),
        "the generated Rust is not clean under the panic-free lints:\n{}\n{}",
        String::from_utf8_lossy(&linted.stderr),
        generated.texts
    );
}

// Every form, a machine's bounded text among them, as lowered expressions.

/// The names of [`FORMS`] and [`FIELD`] typed as the expression layer reads
/// them: each a text, `flag` a `bool`, and `same` the function of two
/// `string` parameters the spliced program declares.
fn texts_ctx() -> TypeCtx<'static> {
    let mut ctx = TypeCtx::new();
    for name in ["word", "above", "field"] {
        ctx.insert_var(name, InferredType::Str);
    }
    ctx.insert_var("flag", InferredType::Bool);
    ctx.insert_func(
        "same",
        FuncSig::new(
            vec![InferredType::Str, InferredType::Str],
            InferredType::Bool,
        ),
    );
    ctx
}

/// `written` lowered for Rust where a value of `slot` is read.
fn lowered(written: &str, slot: InferredType) -> String {
    transpile_into(
        written,
        ExprTarget::Rust,
        &texts_ctx(),
        &HashMap::new(),
        slot,
    )
    .unwrap_or_else(|refused| panic!("`{written}` does not lower: {refused}"))
}

/// Statements that each return their own number, counted from 1, where what
/// they read answers wrong.
struct Cases {
    text: String,
    number: usize,
}

impl Cases {
    fn new() -> Self {
        Cases {
            text: String::new(),
            number: 0,
        }
    }

    /// `statements`, then a return of this case's number where the lowered
    /// `wrong` holds.
    fn push(&mut self, statements: &str, wrong: &str) {
        self.number += 1;
        let number = self.number;
        self.text.push_str(statements);
        self.text.push_str(&format!(
            "    if {wrong} {{\n        return {number};\n    }}\n"
        ));
    }
}

/// `written` lowered for Rust where a place that owns a text is written.
fn owned(written: &str) -> String {
    transpile_into_owned(
        written,
        ExprTarget::Rust,
        &texts_ctx(),
        &HashMap::new(),
        InferredType::Str,
    )
    .unwrap_or_else(|refused| panic!("`{written}` does not lower where it is owned: {refused}"))
    .text
}

/// `written` lowered for Rust where a machine's bounded text is written from
/// it, which copies it through its own constructor.
fn copied(written: &str) -> String {
    transpile_into_copied(
        written,
        ExprTarget::Rust,
        &texts_ctx(),
        &HashMap::new(),
        InferredType::Str,
    )
    .unwrap_or_else(|refused| panic!("`{written}` does not lower where it is copied: {refused}"))
    .text
}

/// The forms of a byte string a machine writes into the bounded byte string it
/// holds: a `&[u8]` `raw`, the `SceBytes` `blob` it holds, the `Vec<u8>` a call
/// `made()` answers, a literal that lands as bytes, and a text that stands as
/// the bytes of its UTF-8, made where it is read.
static BYTE_FORMS: [Form; 5] = [
    Form {
        written: "raw",
        value: "rc",
    },
    Form {
        written: "blob",
        value: "rc.2",
    },
    Form {
        written: "made()",
        value: "beta",
    },
    Form {
        written: "'rc.1'",
        value: "rc.1",
    },
    Form {
        written: "(word + '~')",
        value: "rc~",
    },
];

/// The names of [`BYTE_FORMS`] typed as the expression layer reads them where a
/// machine holds a text as the bytes of its UTF-8.
fn bytes_ctx() -> TypeCtx<'static> {
    let mut ctx = TypeCtx::new();
    ctx.insert_var("raw", InferredType::Bytes);
    ctx.insert_var("blob", InferredType::Bytes);
    ctx.insert_var("word", InferredType::Str);
    ctx.insert_var("flag", InferredType::Bool);
    ctx.insert_func("made", FuncSig::new(Vec::new(), InferredType::Bytes));
    ctx.texts_stand_as_bytes = true;
    ctx
}

/// `written` lowered for Rust where a machine's bounded byte string is written
/// from it, which copies it through its own constructor.
fn copied_bytes(written: &str) -> String {
    transpile_into_copied(
        written,
        ExprTarget::Rust,
        &bytes_ctx(),
        &HashMap::new(),
        InferredType::Bytes,
    )
    .unwrap_or_else(|refused| panic!("`{written}` does not lower as bytes: {refused}"))
    .text
}

/// Every case of the spliced program: each ordering of two of the five forms,
/// each pair of them handed as they are to `same`, and each pair of them
/// chosen by `flag` and read by [`choice_conditions`],
/// assigned to the `String` `held`, written into the machine's bounded text
/// `copy` as a machine writes one, handed to `same` as an argument, and
/// written into the destination `out` as a returned text is; and each pair of
/// [`BYTE_FORMS`] chosen by `flag` and written into the machine's bounded byte
/// string `copy_bytes`.
fn spliced_cases() -> Cases {
    let forms: Vec<&Form> = FORMS.iter().chain(std::iter::once(&FIELD)).collect();
    let mut cases = Cases::new();
    for cond in ordering_conditions(&forms) {
        cases.push("", &lowered(&cond, InferredType::Bool));
    }
    for (left, right) in pairs(&forms) {
        cases.push(
            "",
            &lowered(&lent_to_same(left, right, "same"), InferredType::Bool),
        );
        let choice = chosen(left, right);
        for cond in choice_conditions(left, right) {
            cases.push("", &lowered(&cond, InferredType::Bool));
        }
        let want = lowered(&wanted(left, right), InferredType::Str);
        let value = lowered(&choice, InferredType::Str);
        cases.push(
            &format!("    held = {};\n", owned(&choice)),
            &format!("held != ({want})"),
        );
        cases.push(
            &format!("    copy = Held::within::<16>(&({}));\n", copied(&choice)),
            &format!("copy != ({want})"),
        );
        cases.push("", &format!("!same({value}, {want})"));
        cases.push(
            &format!("    out.assign_str(&({value})).expect(\"the text fits\");\n"),
            &format!("out != ({want})"),
        );
    }
    let byte_forms: Vec<&Form> = BYTE_FORMS.iter().collect();
    for (left, right) in pairs(&byte_forms) {
        cases.push(
            &format!(
                "    copy_bytes = HeldBytes::within::<16>(&({}));\n",
                copied_bytes(&chosen(left, right))
            ),
            &format!(
                "copy_bytes.as_slice() != (if flag {{ &b{:?}[..] }} else {{ &b{:?}[..] }})",
                left.value, right.value
            ),
        );
    }
    cases
}

/// A program that holds each name in the Rust type its form has (`word` a
/// `&str` parameter, `above` a `String` local, `field` the `SceString` a
/// machine holds a bounded text in; `raw` a `&[u8]`, `blob` the `SceBytes` a
/// machine holds a bounded byte string in, `made` a function that answers a
/// `Vec<u8>`) and runs `cases` under `flag` true and false.
fn spliced_program(cases: &Cases) -> String {
    format!(
        "#![allow(unused_assignments, unused_mut, unused_variables)]\n\
         type Held = ::sce_forge_runtime::portable::SceString<16, ::sce_forge_runtime::portable::Inline>;\n\
         type HeldBytes = ::sce_forge_runtime::portable::SceBytes<16, ::sce_forge_runtime::portable::Inline>;\n\
         fn made() -> Vec<u8> {{\n    b{made:?}.to_vec()\n}}\n\
         fn same(t: &str, u: &str) -> bool {{\n    t == u\n}}\n\
         fn probe(word: &str, flag: bool) -> usize {{\n\
         \x20   let above: String = String::from({above:?});\n\
         \x20   let field: Held = Held::from_text({field:?}).expect(\"the text fits\");\n\
         \x20   let mut held = String::new();\n\
         \x20   let mut copy = Held::new();\n\
         \x20   let mut out = Held::new();\n\
         \x20   let raw: &[u8] = b{raw:?};\n\
         \x20   let blob: HeldBytes = HeldBytes::from_slice(b{blob:?}).expect(\"the bytes fit\");\n\
         \x20   let mut copy_bytes = HeldBytes::new();\n\
         {cases}\
         \x20   0\n\
         }}\n\
         fn main() {{\n    println!(\"{{}} {{}}\", probe({WORD:?}, true), probe({WORD:?}, false));\n}}\n",
        above = FORMS[1].value,
        field = FIELD.value,
        raw = BYTE_FORMS[0].value,
        blob = BYTE_FORMS[1].value,
        made = BYTE_FORMS[2].value,
        cases = cases.text,
    )
}

/// Every case of the five forms, the `SceString` among them, lowered, spliced,
/// compiled and run: each ordering answers as the order of `str` does, each
/// choice is read as the text it chooses wherever it is read or written, and
/// each choice of two byte strings is written whole into a bounded byte
/// string, so the program prints 0 under both values of `flag`.
#[test]
fn every_form_a_machines_bounded_text_among_them_compiles_and_answers_as_str_does() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run lowered comparisons of texts of every form",
    ) else {
        return;
    };
    let program = spliced_program(&spliced_cases());
    let dir = tempfile::tempdir().expect("a scratch directory");
    let main = dir.path().join("main.rs");
    std::fs::write(&main, &program).expect("write the program");
    let printed = build_and_run(&rustc, &main, &program);
    assert_eq!(
        printed, "0 0",
        "a lowered case answered wrong (its number is printed)"
    );
}
