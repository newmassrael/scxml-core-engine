// SCE-MAP: crossfile_validator_codec:4 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="validator")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.

package com.sce.generated.crossfile_validator_codec
import com.sce.generated.codec_simple_frame.*

data class ValidationResult(val valid: Boolean, val reason: String)

class CrossfileValidatorCodec {

    // Imported kinds (cross-file composition)
    private val vFrame: CodecSimpleFrame = CodecSimpleFrame()

    fun validate(msgId: UByte, payload: UShort): ValidationResult {
        if (payload.toInt() > 4095)
            return ValidationResult(false, "payload_out_of_range")
        if (!(this.vFrame.msgId == msgId && this.vFrame.payload == payload))
            return ValidationResult(false, "plausibility_failed")
        return ValidationResult(true, "")
    }
}
