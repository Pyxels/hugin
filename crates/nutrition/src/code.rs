//! Barcodes: every spelling of a code becomes the one Open Food Facts keeps the product under.

use std::fmt;
use std::str::FromStr;

/// The code is not whole, or a digit is wrong.
#[derive(Debug, PartialEq, thiserror::Error)]
#[error("not a barcode")]
pub struct InvalidCode;

/// A code with a right check digit: 8 digits, or 13 when it needs more.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Code(String);

impl Code {
    /// Reads what the camera or the user gives: EAN-8, EAN-13, UPC-A or UPC-E, the last with all
    /// its 8 digits.
    pub fn read(text: &str) -> Result<Self, InvalidCode> {
        let digits: String = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect();
        let long = expand(&digits).ok_or(InvalidCode).and_then(|c| c.parse());
        // Both kinds can start with 0 or 1, and one in ten codes is valid as either. An EAN-8 with
        // 0 is not sold in shops, one with 1 is, unlike a UPC-E with 1.
        if digits.starts_with('0') {
            long.or_else(|_| digits.parse())
        } else {
            digits.parse().or(long)
        }
    }

    /// Whether a shop made the code up, as on goods it weighs. Discounters print 8 digits that
    /// start with 2 on ordinary packs.
    pub(crate) fn is_shop_label(&self) -> bool {
        // A UPC-A that starts with 2 has a 0 before it here.
        self.0.len() == 13 && (self.0.starts_with('2') || self.0.starts_with("02"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Reads a code as it was displayed, or as Open Food Facts gives it: never a UPC-E.
impl FromStr for Code {
    type Err = InvalidCode;

    fn from_str(text: &str) -> Result<Self, InvalidCode> {
        let is_code = matches!(text.len(), 8 | 12..=14) && text.bytes().all(|b| b.is_ascii_digit());
        let significant = text.trim_start_matches('0');
        if !is_code || significant.is_empty() || significant.len() > 13 || !is_checked(text) {
            return Err(InvalidCode);
        }
        Ok(Self(if significant.len() <= 8 {
            format!("{significant:0>8}")
        } else {
            format!("{significant:0>13}")
        }))
    }
}

/// Counted from the right, every second digit weighs 3. Zeros in front change nothing.
fn is_checked(digits: &str) -> bool {
    let weighed = digits.bytes().rev().zip([1, 3].into_iter().cycle());
    let sum: u32 = weighed
        .map(|(b, weight)| u32::from(b - b'0') * weight)
        .sum();
    sum.is_multiple_of(10)
}

/// The UPC-A that a UPC-E is short for.
fn expand(digits: &str) -> Option<String> {
    if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (system, body, check) = (&digits[..1], &digits[1..7], &digits[7..]);
    if !matches!(system, "0" | "1") {
        return None;
    }
    let (start, last) = body.split_at(5);
    let middle = match last {
        "0" | "1" | "2" => format!("{}{last}0000{}", &start[..2], &start[2..]),
        "3" => format!("{}00000{}", &start[..3], &start[3..]),
        "4" => format!("{}00000{}", &start[..4], &start[4..]),
        _ => format!("{start}0000{last}"),
    };
    Some(format!("{system}{middle}{check}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        Code::read(text).unwrap().to_string()
    }

    #[test]
    fn a_product_has_one_code_however_it_is_written() {
        assert_eq!(read("4006381333931"), "4006381333931");
        assert_eq!(read(" 4 006381-333931 "), "4006381333931");
        // UPC-A, also with the zeros some scanners add.
        for text in ["036000291452", "0036000291452", "00036000291452"] {
            assert_eq!(read(text), "0036000291452");
        }
        for text in ["96385074", "0000096385074"] {
            assert_eq!(read(text), "96385074");
        }
    }

    #[test]
    fn upc_e_is_the_upc_a_it_is_short_for() {
        for (short, long) in [
            ("04252614", "0042100005264"),
            ("01234505", "0012000003455"),
            ("01234531", "0012300000451"),
            ("01234543", "0012340000053"),
            ("01234565", "0012345000065"),
        ] {
            assert_eq!(read(short), long, "{short}");
        }
        // Displayed and read back, a code is never taken for a UPC-E.
        assert_eq!("17580120".parse(), Code::read("17580120"));
        assert_eq!(read("17580120"), "17580120");
        assert_eq!("01234565".parse(), Ok(Code("01234565".to_owned())));
    }

    #[test]
    fn what_is_no_code_is_refused() {
        for text in [
            "",
            "4006381333932",
            "400638133393",
            "96385075",
            "00000000",
            "0000000000000",
            // A right check digit, but of a case of goods.
            "14006381333938",
            "400638133393x",
            "\u{664}006381333931",
            "https://example.org",
        ] {
            assert_eq!(Code::read(text), Err(InvalidCode), "{text}");
        }
    }

    #[test]
    fn long_codes_that_start_with_2_are_labels_of_a_shop() {
        for (text, is_label) in [
            ("2012345012349", true),
            ("212345678909", true),
            ("20123451", false),
            ("4006381333931", false),
            ("0036000291452", false),
        ] {
            let code = Code::read(text).unwrap();
            assert_eq!(code.is_shop_label(), is_label, "{text}");
        }
    }
}
