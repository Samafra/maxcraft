//! Structured failures shared by the engine libraries.
//! The UI can translate the stable code without parsing a diagnostic message.

use std::fmt;

/// Engine errors contain no localized presentation strings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreError {
    NonFiniteInput,
    NonFiniteResult,
    DivisionByZero,
    ZeroLength,
    IdExhausted,
    SingularMatrix,
    NonAffineMatrix,
    InvalidBounds,
    InvalidInterpolation,
}

pub type CoreResult<T> = Result<T, CoreError>;

impl CoreError {
    /// Stable machine-readable error code; not a user-facing message.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NonFiniteInput => "core.non_finite_input",
            Self::NonFiniteResult => "core.non_finite_result",
            Self::DivisionByZero => "core.division_by_zero",
            Self::ZeroLength => "core.zero_length",
            Self::IdExhausted => "core.id_exhausted",
            Self::SingularMatrix => "core.singular_matrix",
            Self::NonAffineMatrix => "core.non_affine_matrix",
            Self::InvalidBounds => "core.invalid_bounds",
            Self::InvalidInterpolation => "core.invalid_interpolation",
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_distinct_and_stable() {
        let cases = [
            (CoreError::NonFiniteInput, "core.non_finite_input"),
            (CoreError::NonFiniteResult, "core.non_finite_result"),
            (CoreError::DivisionByZero, "core.division_by_zero"),
            (CoreError::ZeroLength, "core.zero_length"),
            (CoreError::IdExhausted, "core.id_exhausted"),
            (CoreError::SingularMatrix, "core.singular_matrix"),
            (CoreError::NonAffineMatrix, "core.non_affine_matrix"),
            (CoreError::InvalidBounds, "core.invalid_bounds"),
            (CoreError::InvalidInterpolation, "core.invalid_interpolation"),
        ];
        for (error, code) in cases {
            assert_eq!(error.code(), code);
            assert_eq!(error.to_string(), code);
        }
    }
}
