//! Decimal numbers to and from nano-units, exactly.

use crate::geometry::LIMIT;

const PLACES: u32 = 9;

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// Takes a sign off the front: (is it a minus, the rest).
fn sign(text: &[u8]) -> (bool, &[u8]) {
    match text {
        [b'-', rest @ ..] => (true, rest),
        [b'+', rest @ ..] => (false, rest),
        _ => (false, text),
    }
}

/// A decimal number (as DXF writes it: sign, digits, point, digits, and an optional exponent) in
/// nano-units, rounded half away from zero past the 9th decimal place. Blanks around it are allowed.
/// None if it is not such a number, has more than 30 digits, or is LIMIT or more in magnitude.
pub fn parse_nano(text: &[u8]) -> Option<i64> {
    let start = text.iter().position(|&b| !is_blank(b))?;
    let end = text.iter().rposition(|&b| !is_blank(b))? + 1;
    let (negative, text) = sign(&text[start..end]);

    let (mantissa, exponent) = match text.iter().position(|b| matches!(b, b'e' | b'E')) {
        Some(e) => (&text[..e], parse_exponent(&text[e + 1..])?),
        None => (text, 0),
    };
    let mut digits: i128 = 0;
    let mut count = 0;
    let mut point: Option<i64> = None;
    for &b in mantissa {
        match b {
            b'0'..=b'9' => {
                count += 1;
                if count > 30 {
                    return None;
                }
                digits = digits * 10 + (b - b'0') as i128;
                point = point.map(|places| places + 1);
            }
            b'.' if point.is_none() => point = Some(0),
            _ => return None,
        }
    }
    if count == 0 {
        return None;
    }
    // The value is digits · 10^(exponent − places); in nano-units, digits · 10^shift.
    let shift = exponent + PLACES as i64 - point.unwrap_or(0);
    let value = if digits == 0 || shift < -38 {
        // Fewer than 31 digits over 10^39 or more round to 0.

        0
    } else if shift >= 0 {
        digits.checked_mul(10i128.checked_pow(shift as u32)?)?
    } else {
        let unit = 10i128.checked_pow(-shift as u32)?;
        digits.checked_add(unit / 2)? / unit
    };
    if value >= LIMIT as i128 {
        return None;
    }
    Some(if negative { -(value as i64) } else { value as i64 })
}

fn parse_exponent(text: &[u8]) -> Option<i64> {
    let (negative, digits) = sign(text);
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for &b in digits {
        if value > 1000 || !b.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (b - b'0') as i64;
    }
    Some(if negative { -value } else { value })
}

/// Nano-units as a decimal number of drawing units, with no trailing zeros.
pub fn format_nano(value: i64) -> String {
    let size = format_scaled(value.unsigned_abs() as u128, PLACES);
    if value < 0 { format!("-{size}") } else { size }
}

/// value / 10^places as an exact decimal, with no trailing zeros. `places` is at most 38.
pub fn format_scaled(value: u128, places: u32) -> String {
    let unit = 10u128.pow(places);
    let (whole, part) = (value / unit, value % unit);
    if part == 0 {
        return whole.to_string();
    }
    let digits = format!("{part:0width$}", width = places as usize);
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_exactly() {
        let nano = |text: &str| parse_nano(text.as_bytes());
        assert_eq!(nano(" -1.5 "), Some(-1_500_000_000));
        assert_eq!(nano("+.25e1"), Some(2_500_000_000));
        assert_eq!(nano("0.0000000005"), Some(1));
        assert_eq!(nano("0.00000000049"), Some(0));
        assert_eq!(nano("0.1"), Some(100_000_000));
        assert_eq!(nano("0e999"), Some(0));
        assert_eq!([nano("1.2e-46"), nano("1.2e-47"), nano("1.2e-49")], [Some(0); 3]);
        for bad in ["", " ", ".", "-", "1.2.3", "1 2", "1e", "1e+", "x", "4611686019", "1e30", "1e99999"] {
            assert_eq!(nano(bad), None, "{bad}");
        }
    }

    #[test]
    fn numbers_come_back() {
        for v in [0, 1, -1, 1_000_000_000, -1_500_000_000, 123_456_789_012, LIMIT - 1, 1 - LIMIT] {
            assert_eq!(parse_nano(format_nano(v).as_bytes()), Some(v));
        }
        assert_eq!(format_nano(-1_500_000_000), "-1.5");
        assert_eq!(format_scaled(10, 18), "0.00000000000000001");
    }
}
