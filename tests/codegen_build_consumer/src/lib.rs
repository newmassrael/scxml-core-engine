// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The modules the build script generated, declared where they are wanted.
//! An imported unit is a sibling of the unit that imports it
//! (`super::is_leap_year`), so both are declared in one module.

/// The standard time algorithms: `days_in_month` and `is_leap_year`.
pub mod time {
    include!(concat!(env!("OUT_DIR"), "/time.rs"));
}

#[cfg(test)]
mod tests {
    use super::time::days_in_month::days_in_month;
    use super::time::is_leap_year::is_leap_year;
    use sce_forge_runtime::algorithm::AlgorithmError;

    /// The generated algorithms answer as their documents say: February of a
    /// leap year through the imported `is_leap_year`, and a month outside
    /// 1..12 refused by its precondition.
    #[test]
    fn the_generated_algorithms_answer_as_their_documents_say() {
        assert!(is_leap_year(2024));
        assert!(!is_leap_year(1900));
        assert_eq!(days_in_month(2024, 2), Ok(29));
        assert_eq!(days_in_month(2023, 2), Ok(28));
        assert_eq!(days_in_month(2026, 13), Err(AlgorithmError::Precondition));
    }
}
