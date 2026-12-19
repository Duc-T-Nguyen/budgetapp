use crate::domain::{DomainError, TransactionType};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

/// Exact monetary value stored in integer minor units (cents) to avoid floating-point drift.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Self = Self(0);

    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    pub const fn from_dollars(dollars: i64) -> Self {
        Self(dollars.saturating_mul(100))
    }

    pub const fn cents(self) -> i64 {
        self.0
    }

    pub const fn is_positive(self) -> bool {
        self.0 > 0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// Converts a legacy floating-point dollar amount into exact cents.
    pub fn from_dollars_f64(value: f64) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        let scaled = (value * 100.0).round();
        if scaled < i64::MIN as f64 || scaled > i64::MAX as f64 {
            return None;
        }
        Some(Self(scaled as i64))
    }

    /// Parses a user-entered dollar string (e.g. `"42"`, `"1,250.50"`, `"$19.9"`, `".75"`)
    /// directly into integer cents without intermediate float rounding.
    pub fn parse_positive_dollars(input: &str) -> Result<Self, DomainError> {
        let trimmed = input.trim().trim_start_matches('$').trim();
        if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with('+') {
            return Err(DomainError::InvalidAmount);
        }

        let cleaned: String = trimmed.chars().filter(|&c| c != ',').collect();
        if cleaned.is_empty() {
            return Err(DomainError::InvalidAmount);
        }

        let mut parts = cleaned.split('.');
        let whole_str = parts.next().unwrap_or("");
        let frac_str = parts.next();
        if parts.next().is_some() {
            return Err(DomainError::InvalidAmount);
        }

        if whole_str.is_empty() && frac_str.map_or(true, str::is_empty) {
            return Err(DomainError::InvalidAmount);
        }

        let whole: i64 = if whole_str.is_empty() {
            0
        } else {
            if !whole_str.bytes().all(|b| b.is_ascii_digit()) {
                return Err(DomainError::InvalidAmount);
            }
            whole_str
                .parse::<i64>()
                .map_err(|_| DomainError::InvalidAmount)?
        };

        let frac_cents: i64 = match frac_str {
            None | Some("") => 0,
            Some(f) => {
                if f.len() > 2 || !f.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(DomainError::InvalidAmount);
                }
                let raw = f.parse::<i64>().map_err(|_| DomainError::InvalidAmount)?;
                if f.len() == 1 {
                    raw * 10
                } else {
                    raw
                }
            }
        };

        let total = whole
            .checked_mul(100)
            .and_then(|w| w.checked_add(frac_cents))
            .ok_or(DomainError::InvalidAmount)?;

        if total <= 0 {
            return Err(DomainError::InvalidAmount);
        }

        Ok(Self(total))
    }

    /// Parses an optional budget limit string (`""` -> `Ok(None)`, positive dollar value -> `Ok(Some)`).
    pub fn parse_optional_limit(input: &str) -> Result<Option<Self>, DomainError> {
        if input.trim().is_empty() {
            return Ok(None);
        }
        Self::parse_positive_dollars(input)
            .map(Some)
            .map_err(|_| DomainError::InvalidBudgetLimit)
    }

    /// Formats as `"$12.34"` or `"-$12.34"`.
    pub fn format_dollars(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        format!("{}${}.{:02}", sign, abs / 100, abs % 100)
    }

    /// Formats rounded whole dollars (`"$1500"`), useful for compact budget badges.
    pub fn format_whole_dollars(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let rounded_dollars = (abs + 50) / 100;
        format!("{}${}", sign, rounded_dollars)
    }

    /// Formats for editable inputs: `"600"` if whole dollars, `"12.50"` otherwise.
    pub fn format_input(self) -> String {
        let abs = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        if abs % 100 == 0 {
            format!("{}{}", sign, abs / 100)
        } else {
            format!("{}{}.{:02}", sign, abs / 100, abs % 100)
        }
    }

    /// Formats signed transaction amount (`"+$120.00"` or `"-$45.50"`).
    pub fn format_signed(self, tx_type: TransactionType) -> String {
        let sign = match tx_type {
            TransactionType::Income => "+",
            TransactionType::Expense => "-",
        };
        let abs = self.0.unsigned_abs();
        format!("{}${}.{:02}", sign, abs / 100, abs % 100)
    }

    /// Safe floating-point ratio (`self / denom`) for progress bars and percentages.
    pub fn ratio_of(self, denom: Money) -> f64 {
        if denom.0 == 0 {
            0.0
        } else {
            self.0 as f64 / denom.0 as f64
        }
    }

    /// Integer division by a positive count (for averages).
    pub fn div_count(self, count: usize) -> Self {
        if count == 0 {
            Self::ZERO
        } else {
            Self(self.0 / count as i64)
        }
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_dollars())
    }
}

impl Add for Money {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_add(rhs.0);
    }
}

impl Sub for Money {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0.saturating_sub(rhs.0))
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.saturating_sub(rhs.0);
    }
}

impl Neg for Money {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self(self.0.saturating_neg())
    }
}

impl Sum for Money {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, |acc, x| acc + x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_dollar_strings_without_float_drift() {
        assert_eq!(Money::parse_positive_dollars("0.10").unwrap().cents(), 10);
        assert_eq!(Money::parse_positive_dollars("0.20").unwrap().cents(), 20);
        assert_eq!(
            (Money::parse_positive_dollars("0.10").unwrap()
                + Money::parse_positive_dollars("0.20").unwrap())
            .cents(),
            30
        );
        assert_eq!(
            Money::parse_positive_dollars("$1,250.5").unwrap().cents(),
            125_050
        );
        assert_eq!(Money::parse_positive_dollars(".75").unwrap().cents(), 75);
        assert_eq!(Money::parse_positive_dollars("42").unwrap().cents(), 4200);
    }

    #[test]
    fn rejects_invalid_or_non_positive_amounts() {
        for bad in ["", "0", "0.00", "-10", "12.345", "1.2.3", "abc", "$"] {
            assert!(
                Money::parse_positive_dollars(bad).is_err(),
                "expected error for {:?}",
                bad
            );
        }
    }

    #[test]
    fn formatting_handles_negative_and_whole_values() {
        assert_eq!(Money::from_cents(150_000).format_dollars(), "$1500.00");
        assert_eq!(Money::from_cents(-4250).format_dollars(), "-$42.50");
        assert_eq!(Money::from_cents(60_000).format_input(), "600");
        assert_eq!(Money::from_cents(60_050).format_input(), "600.50");
        assert_eq!(
            Money::from_cents(4550).format_signed(TransactionType::Expense),
            "-$45.50"
        );
    }
}
