#![doc = "SCE-MAP: crossfile_validator_filter:14 :: _forge_body"]
// SCE-MAP: crossfile_validator_filter:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="validator")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::filter_low_pass::FilterLowPass;

// pub API: validators expose `ValidationResult` to downstream consumers
// (SCE_FORGE.md §7 validator). Fixtures that don't exercise the `reason`
// field would otherwise emit dead_code.
#[derive(Debug)]
#[allow(dead_code)]
pub struct ValidationResult {
    pub valid: bool,
    pub reason: String,
}

pub struct CrossfileValidatorFilter {
    // Imported kinds (cross-file composition)
    #[allow(dead_code)]
    v_smoother: FilterLowPass,
}

impl Default for CrossfileValidatorFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossfileValidatorFilter {
    pub fn new() -> Self {
        Self {
            v_smoother: FilterLowPass::new(),
        }
    }

    /// The `smoother` the document imports, which the validator holds.
    #[allow(dead_code, non_snake_case)]
    pub fn smoother(&mut self) -> &mut FilterLowPass {
        &mut self.v_smoother
    }

    #[allow(
        clippy::bool_comparison,
        clippy::manual_range_contains,
        clippy::nonminimal_bool,
        clippy::neg_cmp_op_on_partial_ord,
        clippy::comparison_to_empty
    )]
    pub fn validate(&mut self, raw_sample: f64, threshold: f64) -> ValidationResult {
        if !(self.v_smoother.update(raw_sample) < threshold) {
            return ValidationResult { valid: false, reason: "plausibility_failed".to_string() };
        }
        ValidationResult { valid: true, reason: String::new() }
    }
}
