# What the templates say of a backend is asked through a trait (ADR 0245)

Nine methods of `Language` read their answer off the templates compiled into the generator. They are the methods of the
trait `sce_build::generator::LanguageTemplates` now, which `Language` implements, so that the crate of the languages is
compiled without the templates. No answer moves.

## Who it concerns

Rust that calls `sce_build` and asks a `Language` for one of these: `script_engine_language`, `default_script_engine_target`,
`supports_script_engine_target`, `can_lower_expressions_on_request`, `lowers_expressions_at_build_time`,
`writes_saved_state`, `migrated_expression_sites`, `unmigrated_expression_sites`, `unclassified_expression_sites`. Who
runs `sce-codegen` or names a language alone meets nothing.

## What to do

Bring the trait in beside the language: `use sce_build::generator::{Language, LanguageTemplates};`. The calls stay as they
are. `Language::runtime_tree`, which one test of this repository asked, is no method any more.
