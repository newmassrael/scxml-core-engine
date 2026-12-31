// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An operation of decimals is exact, or names how it rounds (docs/adr/0162,
//! D3 to D7), in the algorithm Rust generates.
//!
//! * Each answer a test names is the answer of the generated algorithm, compiled
//!   against the runtime and run.
//! * What no exact result can be written for, and what no decimal may meet, is
//!   refused by its code.
//! * An operation is proved where it is built or checked where it runs, as an
//!   integer's is (docs/adr/0133), and one neither proves in an algorithm that
//!   declares no `may-fail` is refused.

use crate::common;

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The import of the enum a rounding's mode is a value of.
const ROUNDING: &str =
    "  <sce:import kind=\"enum\" src=\"sce:std/decimal/rounding.scxml\" as=\"Rounding\"/>\n";

/// One algorithm: its parameters by name and type, what it returns, whether it
/// declares it may fail, and the statements of its body.
struct Algorithm<'a> {
    name: &'a str,
    imports: &'a str,
    consts: &'a str,
    params: &'a [(&'a str, &'a str)],
    returns: &'a str,
    may_fail: bool,
    body: &'a str,
}

impl Algorithm<'_> {
    fn document(&self) -> String {
        let params: String = self
            .params
            .iter()
            .map(|(name, ty)| {
                let ty = ty.replace('<', "&lt;");
                format!("    <sce:param name=\"{name}\" type=\"{ty}\"/>\n")
            })
            .collect();
        let may_fail = if self.may_fail {
            " may-fail=\"true\""
        } else {
            ""
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{}" version="1.0">
{ROUNDING}{}  <sce:signature>
{params}    <sce:return type="{}"{may_fail}/>
  </sce:signature>
{}  <sce:body>
{}  </sce:body>
</scxml>
"#,
            self.name, self.imports, self.returns, self.consts, self.body
        )
    }
}

/// The algorithm `probe` of one return, `expr`.
fn returning<'a>(
    params: &'a [(&'a str, &'a str)],
    returns: &'a str,
    may_fail: bool,
    body: &'a str,
) -> Algorithm<'a> {
    Algorithm {
        name: "probe",
        imports: "",
        consts: "",
        params,
        returns,
        may_fail,
        body,
    }
}

/// `<sce:return expr="…"/>` of `expr`.
fn value(expr: &str) -> String {
    let expr = expr.replace('&', "&amp;").replace('<', "&lt;");
    format!("    <sce:return expr=\"{expr}\"/>\n")
}

/// The units `lang` generates of `algorithms`, the last of which is asked for,
/// or the code and the message of its first refusal.
fn generated(
    algorithms: &[Algorithm<'_>],
    lang: Language,
) -> Result<Vec<(String, String)>, (String, String)> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for algorithm in algorithms {
        std::fs::write(
            dir.path().join(format!("{}.scxml", algorithm.name)),
            algorithm.document(),
        )
        .expect("write a document");
    }
    let mut units = Vec::new();
    for algorithm in algorithms {
        let path = dir.path().join(format!("{}.scxml", algorithm.name));
        let output =
            sce_build::compile_forge_file(&path, lang, &[], &ForgeCompileOptions::default())
                .map_err(|refused| {
                    let code = serde_json::to_value(refused.error.to_diagnostics()[0].code)
                        .expect("a code serialises");
                    let code = code.as_str().expect("a code is a string").to_string();
                    (code, refused.error.to_string())
                })?;
        units.extend(output.files);
    }
    Ok(units)
}

/// The Rust of `algorithm`, every space removed, or its refusal.
fn rust(algorithm: Algorithm<'_>) -> Result<String, (String, String)> {
    generated(&[algorithm], Language::Rust).map(|units| {
        let (_, text) = units
            .iter()
            .find(|(file, _)| file == "probe.rs")
            .expect("a unit named for the document");
        text.lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(|line| line.chars().filter(|c| !c.is_whitespace()))
            .collect()
    })
}

/// The code `algorithm` is refused by on Rust.
fn refused(algorithm: Algorithm<'_>) -> String {
    match rust(algorithm) {
        Ok(text) => panic!("the document is generated:\n{text}"),
        Err((code, _)) => code,
    }
}

/// What the flags that find the runtime of a generated unit are, the runtime
/// built once for every test of this file.
fn runtime_flags() -> &'static [String] {
    static FLAGS: OnceLock<(tempfile::TempDir, Vec<String>)> = OnceLock::new();
    &FLAGS
        .get_or_init(|| {
            let scratch = tempfile::tempdir().expect("a scratch directory for the runtime");
            let flags = common::rust_runtime::rustc_flags(scratch.path());
            (scratch, flags)
        })
        .1
}

/// Each line a program prints that evaluates `calls` over the units of
/// `algorithms`, each call shown as `{:?}` shows it or, of a decimal, as its
/// text: `d("2.50")` in a call is the decimal of that text, and `t(…)` its text.
/// `None` where there is no `rustc` to compile with.
fn answers(algorithms: &[Algorithm<'_>], calls: &[&str]) -> Option<Vec<String>> {
    let rustc = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run generated algorithms of decimals",
    )?;
    let units = generated(algorithms, Language::Rust)
        .unwrap_or_else(|(code, message)| panic!("{code}: {message}"));
    let dir = tempfile::tempdir().expect("a scratch directory");
    let rounding = sce_build::compile_forge_file(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("sce-build has a parent")
            .join("stdlib/decimal/rounding.scxml"),
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|refused| panic!("the vocabulary does not generate: {}", refused.error));
    let mut modules = String::new();
    let mut texts = String::new();
    for (file, text) in units.iter().chain(&rounding.files) {
        let Some(module) = file.strip_suffix(".rs") else {
            continue;
        };
        let declared = format!("pub mod {module};\n");
        if !modules.contains(&declared) {
            modules.push_str(&declared);
        }
        std::fs::write(dir.path().join(file), text).expect("write the unit");
        texts.push_str(text);
    }
    let printed: String = calls
        .iter()
        .map(|call| format!("    println!(\"{{}}\", {call});\n"))
        .collect();
    let main = dir.path().join("main.rs");
    std::fs::write(
        &main,
        format!(
            "#![allow(dead_code, unused_imports)]\n{modules}\
             use sce_forge_runtime::algorithm::AlgorithmError;\n\
             fn d<T: core::str::FromStr>(text: &str) -> T {{\n    \
                 text.parse().ok().expect(\"a canonical text\")\n}}\n\
             fn t<T: ToString>(answer: Result<T, AlgorithmError>) -> String {{\n    \
                 answer.map_or_else(|failed| format!(\"{{failed:?}}\"), |held| held.to_string())\n}}\n\
             fn main() {{\n{printed}}}\n"
        ),
    )
    .expect("write the program");
    let program = dir.path().join("program");
    let built = Command::new(rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(runtime_flags())
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the Rust does not compile:\n{}\n{texts}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "the program fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    Some(
        String::from_utf8_lossy(&ran.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
    )
}

/// [`answers`] of the one algorithm `probe`, held to `wanted`.
fn answers_are(algorithm: Algorithm<'_>, calls: &[&str], wanted: &[&str]) {
    if let Some(said) = answers(&[algorithm], calls) {
        assert_eq!(said, wanted);
    }
}

#[test]
fn a_product_is_rounded_once() {
    // 1.005 * 1.1 is 1.1055. An operand rounded first gives 1.10.
    let body = value("roundingMul(price, rate, 2, Rounding.ties_to_even)");
    answers_are(
        returning(
            &[("price", "decimal(4, 3)"), ("rate", "decimal(2, 1)")],
            "decimal(4, 2)",
            false,
            &body,
        ),
        &["probe::probe(d(\"1.005\"), d(\"1.1\"))"],
        &["1.11"],
    );
}

#[test]
fn a_literal_operand_is_rounded_as_a_value_is() {
    let body = value("roundingMul(1.005, 1.1, 2, Rounding.ties_to_even)");
    answers_are(
        returning(&[], "decimal(3, 2)", false, &body),
        &["probe::probe()"],
        &["1.11"],
    );
}

#[test]
fn a_nan_made_a_decimal_fails_precondition() {
    let body = value("toDecimal(real, 2, Rounding.ties_to_even)");
    answers_are(
        returning(&[("real", "float64")], "decimal(9, 2)", true, &body),
        &[
            "t(probe::probe(f64::NAN))",
            "t(probe::probe(f64::INFINITY))",
            "t(probe::probe(0.125))",
            "t(probe::probe(1e9))",
        ],
        &["Precondition", "Precondition", "0.12", "Overflow"],
    );
}

#[test]
fn a_mode_held_by_a_variable_rounds_as_it_says() {
    let body = value("quantize(amount, 1, mode)");
    let modes: Vec<String> = [
        "TiesToEven",
        "TiesToAway",
        "TowardPositive",
        "TowardNegative",
        "TowardZero",
    ]
    .iter()
    .map(|mode| format!("probe::probe(d(\"-2.25\"), rounding::Rounding::{mode})"))
    .collect();
    let calls: Vec<&str> = modes.iter().map(String::as_str).collect();
    answers_are(
        returning(
            &[("amount", "decimal(9, 2)"), ("mode", "enum:Rounding")],
            "decimal(9, 1)",
            false,
            &body,
        ),
        &calls,
        &["-2.2", "-2.3", "-2.2", "-2.3", "-2.2"],
    );
}

#[test]
fn a_decimal_and_a_real_in_one_operation_are_refused() {
    for expr in ["amount + real", "amount < real", "flag ? amount : real"] {
        let body = value(expr);
        assert_eq!(
            refused(returning(
                &[
                    ("amount", "decimal(9, 2)"),
                    ("real", "float64"),
                    ("flag", "bool"),
                ],
                if expr.contains('<') {
                    "bool"
                } else {
                    "decimal(38, 2)"
                },
                true,
                &body,
            )),
            "expression/type-mismatch",
            "{expr}"
        );
    }
}

#[test]
fn an_exponent_literal_meeting_a_decimal_is_refused() {
    let body = value("amount + 1.5e3");
    assert_eq!(
        refused(returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(38, 2)",
            true,
            &body,
        )),
        "expression/type-mismatch"
    );
}

#[test]
fn a_decimal_stored_where_a_real_is_declared_is_refused() {
    let body = value("amount");
    assert_eq!(
        refused(returning(
            &[("amount", "decimal(9, 2)")],
            "float64",
            false,
            &body,
        )),
        "expression/type-mismatch"
    );
}

#[test]
fn to_float64_of_a_tenth_is_the_binary64_tenth() {
    let body = value("toFloat64(tenth)");
    answers_are(
        returning(&[("tenth", "decimal(1, 1)")], "float64", false, &body),
        &["probe::probe(d(\"0.1\")).to_bits() == 0.1f64.to_bits()"],
        &["true"],
    );
}

#[test]
fn a_decimal_joined_to_a_string_is_its_canonical_text() {
    let body = value("'total ' + amount === 'total -2.50'");
    answers_are(
        returning(&[("amount", "decimal(9, 2)")], "bool", false, &body),
        &["probe::probe(d(\"-2.50\"))"],
        &["true"],
    );
}

#[test]
fn a_conditional_of_two_decimal_types_is_the_least_type_holding_both() {
    let params = [
        ("flag", "bool"),
        ("amount", "decimal(9, 2)"),
        ("rate", "decimal(5, 4)"),
    ];
    let body = value("flag ? amount : rate");
    // Seven integer digits of the one and four fraction digits of the other.
    answers_are(
        returning(&params, "decimal(11, 4)", false, &body),
        &[
            "probe::probe(true, d(\"9999999.99\"), d(\"0.0001\"))",
            "probe::probe(false, d(\"9999999.99\"), d(\"0.0001\"))",
        ],
        &["9999999.9900", "0.0001"],
    );
    assert_eq!(
        refused(returning(&params, "decimal(10, 4)", false, &body)),
        "algorithm/undeclared-integer-failure"
    );
}

#[test]
fn an_unproven_decimal_operation_without_may_fail_is_refused() {
    let params = [("amount", "decimal(9, 2)"), ("other", "decimal(9, 2)")];
    for expr in [
        "amount + other",
        "roundingDiv(amount, other, 2, Rounding.ties_to_even)",
    ] {
        let body = value(expr);
        assert_eq!(
            refused(returning(&params, "decimal(9, 2)", false, &body)),
            "algorithm/undeclared-integer-failure",
            "{expr}"
        );
    }
}

#[test]
fn a_product_that_keeps_no_integer_digit_is_refused() {
    let body = value("a * b");
    assert_eq!(
        refused(returning(
            &[("a", "decimal(38, 20)"), ("b", "decimal(38, 18)")],
            "decimal(38, 38)",
            true,
            &body,
        )),
        "expression/decimal-rounding-undeclared"
    );
}

#[test]
fn a_callable_spelled_as_a_rounding_name_is_refused() {
    let half = value("amount");
    let callee = Algorithm {
        name: "half",
        ..returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(9, 2)",
            false,
            &half,
        )
    };
    let body = value("quantize(amount, 1, Rounding.ties_to_even)");
    let caller = Algorithm {
        imports: "  <sce:import kind=\"algorithm\" src=\"half.scxml\" as=\"quantize\"/>\n",
        ..returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(9, 1)",
            false,
            &body,
        )
    };
    let (code, message) =
        generated(&[callee, caller], Language::Rust).expect_err("the name is the vocabulary's");
    assert_eq!(code, "validation/duplicate-id", "{message}");
}

/// docs/adr/0162, D5: a store the types prove and an operation a guard proves
/// are written without a failure, and any other hands one on.
#[test]
fn an_operation_is_proved_by_its_types_or_its_guard_or_checked() {
    let params = [("amount", "decimal(9, 2)"), ("other", "decimal(9, 2)")];
    let sum = value("amount + other");
    let total = rust(returning(&params, "decimal(10, 2)", false, &sum)).expect("a total sum");
    assert!(
        total.contains("algorithm::proven::decimal::sum::<"),
        "{total}"
    );
    assert!(!total.contains("algorithm::decimal::"), "{total}");
    assert!(!total.contains("Result<"), "{total}");

    let checked = rust(returning(&params, "decimal(9, 2)", true, &sum)).expect("a checked store");
    assert!(
        checked.contains("algorithm::decimal::store::<"),
        "{checked}"
    );
    assert!(
        checked.contains("algorithm::proven::decimal::sum::<"),
        "{checked}"
    );

    let guarded = format!(
        "    <sce:if cond=\"other === 0\">\n  {}    </sce:if>\n{}",
        value("0"),
        value("roundingDiv(amount, other, 0, Rounding.toward_zero)")
    );
    let divided =
        rust(returning(&params, "decimal(9, 0)", false, &guarded)).expect("a guarded quotient");
    assert!(
        divided.contains("algorithm::proven::decimal::rounding_quotient::<"),
        "{divided}"
    );
}

#[test]
fn ten_thousand_tenths_sum_to_one_thousand() {
    // Binary64 sums them to 1000.0000000001588.
    let body = "    <sce:var name=\"sum\" type=\"decimal(9, 1)\" init=\"0\"/>\n\
                \x20   <sce:var name=\"i\" type=\"uint32\" init=\"0\"/>\n\
                \x20   <sce:while cond=\"i &lt; 10000\" max-iter=\"10000\">\n\
                \x20     <sce:assign target=\"sum\" expr=\"sum + 0.1\"/>\n\
                \x20     <sce:assign target=\"i\" expr=\"i + 1\"/>\n\
                \x20   </sce:while>\n\
                \x20   <sce:return expr=\"sum\"/>\n";
    answers_are(
        returning(&[], "decimal(9, 1)", true, body),
        &["t(probe::probe())"],
        &["1000.0"],
    );
}

/// A decimal crosses a call as a number does: an argument of another decimal type
/// is brought to the parameter's, and one that may be absent stays so.
#[test]
fn an_algorithm_hands_another_a_decimal() {
    let raised = value("(given ?? 0) + by");
    let callee = Algorithm {
        name: "raised",
        ..returning(
            &[
                ("given", "optional<decimal(9, 2)>"),
                ("by", "decimal(5, 4)"),
            ],
            "decimal(12, 4)",
            false,
            &raised,
        )
    };
    let body = value("Raised(amount, 0.5) + Raised(null, 1)");
    let caller = Algorithm {
        imports: "  <sce:import kind=\"algorithm\" src=\"raised.scxml\" as=\"Raised\"/>\n",
        ..returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(13, 4)",
            false,
            &body,
        )
    };
    if let Some(said) = answers(&[callee, caller], &["probe::probe(d(\"2.50\"))"]) {
        assert_eq!(said, ["4.0000"]);
    }
}

/// `<sce:const>` of `ty`, its value `init`.
fn constant(name: &str, ty: &str, init: &str) -> String {
    let init = init.replace('<', "&lt;");
    format!("  <sce:const name=\"{name}\" type=\"{ty}\" init=\"{init}\"/>\n")
}

/// docs/adr/0162, D6: a constant is folded by the arithmetic the runtime runs, and
/// a body reads it as a value of its type.
#[test]
fn a_constant_of_a_decimal_is_folded_and_read() {
    let consts = [
        constant("RATE", "decimal(4, 3)", "0.025"),
        constant(
            "THIRD",
            "decimal(5, 4)",
            "roundingDiv(1, 3, 4, Rounding.ties_to_even)",
        ),
        constant(
            "QUARTER",
            "decimal(2, 1)",
            "toDecimal(0.25, 1, Rounding.ties_to_away)",
        ),
    ]
    .concat();
    let body = value("roundingMul(amount, RATE, 2, Rounding.ties_to_even) + THIRD + QUARTER");
    let probe = || Algorithm {
        consts: &consts,
        ..returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(13, 4)",
            true,
            &body,
        )
    };
    let text = rust(probe()).expect("an algorithm of constants");
    let ty = "::sce_forge_runtime::portable::decimal::Decimal32";
    for held in [
        format!("pubconstRATE:{ty}<4,3>=<{ty}<4,3>>::constant(25);"),
        format!("pubconstTHIRD:{ty}<5,4>=<{ty}<5,4>>::constant(3333);"),
        format!("pubconstQUARTER:{ty}<2,1>=<{ty}<2,1>>::constant(3);"),
    ] {
        assert!(text.contains(&held), "{held}: {text}");
    }
    answers_are(probe(), &["t(probe::probe(d(\"100.00\")))"], &["3.1333"]);
}

/// A constant has no caller to hand a failure to, and is held to its type as any
/// value of it is.
#[test]
fn a_constant_no_decimal_is_the_value_of_is_refused() {
    let body = value("0");
    for (ty, init, code) in [
        (
            "decimal(9, 2)",
            "roundingDiv(1, 0, 2, Rounding.ties_to_even)",
            "algorithm/const-integer-failure",
        ),
        (
            "decimal(3, 1)",
            "99.9 + 1",
            "algorithm/const-integer-failure",
        ),
        ("decimal(4, 2)", "1.005", "expression/literal-out-of-range"),
        (
            "decimal(4, 2)",
            "1.05 * 1.1",
            "expression/decimal-rounding-undeclared",
        ),
        ("decimal(4, 2)", "1.5e3", "expression/type-mismatch"),
        ("decimal(50, 2)", "1", "validation/attribute-rule-violated"),
    ] {
        let consts = constant("RATE", ty, init);
        assert_eq!(
            refused(Algorithm {
                consts: &consts,
                ..returning(&[], "decimal(9, 2)", false, &body)
            }),
            code,
            "{ty}: {init}"
        );
    }
}

/// An algorithm that names a decimal in a constant alone is refused by the
/// constant.
#[test]
fn every_backend_but_rust_refuses_a_constant_of_a_decimal_by_name() {
    let consts = constant("RATE", "decimal(4, 3)", "0.025");
    let body = value("RATE > 0");
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let probe = Algorithm {
            consts: &consts,
            ..returning(&[], "bool", false, &body)
        };
        let made = generated(&[probe], *lang);
        if *lang == Language::Rust {
            made.expect(name);
            continue;
        }
        let (code, message) = made.expect_err(name);
        assert_eq!(code, "generate/unsupported-feature", "{name}: {message}");
        assert!(
            message.contains("the constant 'RATE'")
                && message.contains(&format!("the {name} backend does not serve one")),
            "{name}: {message}"
        );
    }
}

#[test]
fn every_backend_but_rust_refuses_an_algorithm_of_a_decimal_by_name() {
    for lang in Language::ALL.iter().filter(|lang| **lang != Language::Rust) {
        let name = lang.canonical_name();
        let body = value("amount");
        let probe = returning(
            &[("amount", "decimal(9, 2)")],
            "decimal(9, 2)",
            false,
            &body,
        );
        let (code, message) = generated(&[probe], *lang).expect_err(name);
        assert_eq!(code, "generate/unsupported-feature", "{name}: {message}");
        assert!(
            message.contains(&format!("the {name} backend does not serve one")),
            "{name}: {message}"
        );
    }
}
