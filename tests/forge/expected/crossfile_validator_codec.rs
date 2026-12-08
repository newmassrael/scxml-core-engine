#![doc = "SCE-MAP: crossfile_validator_codec:4 :: _forge_body"]
// SCE-MAP: crossfile_validator_codec:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="validator")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

use super::codec_simple_frame::CodecSimpleFrame;

// pub API: validators expose `ValidationResult` to downstream consumers
// (SCE_FORGE.md §7 validator). Fixtures that don't exercise the `reason`
// field would otherwise emit dead_code.
#[derive(Debug)]
#[allow(dead_code)]
pub struct ValidationResult {
    pub valid: bool,
    pub reason: String,
}

pub struct CrossfileValidatorCodec {
    // Imported kinds (cross-file composition)
    #[allow(dead_code)]
    v_frame: CodecSimpleFrame,
}

impl Default for CrossfileValidatorCodec {
    fn default() -> Self {
        Self::new()
    }
}

impl CrossfileValidatorCodec {
    pub fn new() -> Self {
        Self {
            v_frame: CodecSimpleFrame::new(),
        }
    }

    /// The `frame` the document imports, which the validator holds.
    #[allow(dead_code, non_snake_case)]
    pub fn frame(&mut self) -> &mut CodecSimpleFrame {
        &mut self.v_frame
    }

    #[allow(
        clippy::bool_comparison,
        clippy::manual_range_contains,
        clippy::nonminimal_bool,
        clippy::neg_cmp_op_on_partial_ord,
        clippy::comparison_to_empty
    )]
    pub fn validate(&mut self, msg_id: u8, payload: u16) -> ValidationResult {
        if payload > 4095 {
            return ValidationResult { valid: false, reason: "payload_out_of_range".to_string() };
        }
        if !(self.v_frame.msg_id == msg_id && self.v_frame.payload == payload) {
            return ValidationResult { valid: false, reason: "plausibility_failed".to_string() };
        }
        ValidationResult { valid: true, reason: String::new() }
    }
}
