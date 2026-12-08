// SCE-GENERATED — DO NOT EDIT
// source-hash: f20bd8c0765c3de3d29fc18954202660e7fa34580cc73e35ebfb81713d553137
// source: crossfile_validator_filter.scxml
// SCE-MAP: crossfile_validator_filter.scxml:14 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="validator")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// A validator: a class whose `validate` checks one set of inputs against the document's range,
// rate-of-change and plausibility rules and answers the verdict, the first rule an input fails.
// It keeps the last value of each input a rate-of-change rule reads, so each holder of one
// instance shares them. The verdict is the runtime's, named by its module, so one type serves
// every validator of the module.

import SceForgeRuntime

public final class CrossfileValidatorFilter {
    private let vSmoother = FilterLowPass()

    public init() {}

    public func validate(_ rawSample: Double, _ threshold: Double) -> SceForgeRuntime.ValidationResult {
        if !(self.vSmoother.update(rawSample) < threshold) {
            return SceForgeRuntime.ValidationResult(valid: false, reason: "plausibility_failed")
        }
        return SceForgeRuntime.ValidationResult(valid: true, reason: "")
    }
}
