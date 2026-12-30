//! Validation of currency codes.

/// Check that a currency has the format of an ISO 4217 code, e.g. "CHF".
///
/// Whether the currency exists is not checked. The list of currencies offered
/// to the user comes from the browser.
pub fn validate_currency(code: &str) -> Result<(), &'static str> {
    if code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase()) {
        Ok(())
    } else {
        Err("invalid currency code")
    }
}

/// Check the currency of a cost. A cost without a currency is valid, its
/// currency is unknown.
pub fn validate_cost_currency(cost: Option<i32>, currency: Option<&str>) -> Result<(), &'static str> {
    let Some(currency) = currency else {
        return Ok(());
    };
    if cost.is_none() {
        return Err("currency without cost");
    }
    validate_currency(currency)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_format() {
        // Only the format is checked, not whether the currency exists
        for code in ["CHF", "XQZ"] {
            assert_eq!(validate_currency(code), Ok(()), "{code:?}");
        }
        for code in ["", "chf", "CH", "CHFX", "CH1", "ÄÖÜ", "CHF\n"] {
            assert_eq!(validate_currency(code), Err("invalid currency code"), "{code:?}");
        }
    }

    #[test]
    fn cost_currency() {
        assert_eq!(validate_cost_currency(None, None), Ok(()));
        assert_eq!(validate_cost_currency(Some(5), None), Ok(()));
        assert_eq!(validate_cost_currency(Some(0), Some("CHF")), Ok(()));
        assert_eq!(
            validate_cost_currency(Some(5), Some("chf")),
            Err("invalid currency code")
        );
        assert_eq!(
            validate_cost_currency(None, Some("CHF")),
            Err("currency without cost")
        );
    }
}
