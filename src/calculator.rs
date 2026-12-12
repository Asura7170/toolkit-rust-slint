/// Evaluates an arithmetic expression deterministically: `+ - * /`, parentheses,
/// decimals and unary signs. No code evaluation, no named functions.
pub fn evaluate(input: &str) -> Option<String> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
        depth: 0,
    };
    parser.skip_whitespace();
    let value = parser.expression()?;
    parser.skip_whitespace();
    if parser.pos != parser.bytes.len() || !value.is_finite() {
        return None;
    }
    Some(format_number(value))
}

/// True when the input is a complete arithmetic expression with an operator.
/// A bare number stays a plain search term.
pub fn is_expression(input: &str) -> bool {
    input
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '(' | ')'))
        && evaluate(input).is_some()
}

fn format_number(value: f64) -> String {
    let rounded = (value * 1e10).round() / 1e10;
    if rounded.fract() == 0.0 && rounded.abs() < 9.0e15 {
        format!("{}", rounded as i64)
    } else {
        // f64 Display prints the shortest round-tripping form, so the rounding
        // above hides binary noise (0.1 + 0.2 -> 0.3) without padding zeros.
        format!("{rounded}")
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

/// Deeply nested input (thousands of parentheses or unary signs from a paste)
/// must be rejected, not overflow the stack of the resident process.
const MAX_DEPTH: usize = 100;

impl Parser<'_> {
    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            self.skip_whitespace();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    value -= self.term()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.factor()?;
        loop {
            self.skip_whitespace();
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    value *= self.factor()?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    value /= self.factor()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn factor(&mut self) -> Option<f64> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'+') => {
                self.pos += 1;
                self.enter()?;
                let value = self.factor();
                self.depth -= 1;
                value
            }
            Some(b'-') => {
                self.pos += 1;
                self.enter()?;
                let value = self.factor();
                self.depth -= 1;
                value.map(|value| -value)
            }
            Some(b'(') => {
                self.pos += 1;
                self.enter()?;
                let value = self.expression()?;
                self.depth -= 1;
                self.skip_whitespace();
                if self.peek() != Some(b')') {
                    return None;
                }
                self.pos += 1;
                Some(value)
            }
            Some(byte) if byte.is_ascii_digit() || byte == b'.' => self.number(),
            _ => None,
        }
    }

    fn enter(&mut self) -> Option<()> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        Some(())
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.pos;
        while matches!(self.peek(), Some(byte) if byte.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while matches!(self.peek(), Some(byte) if byte.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse()
            .ok()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate, is_expression};

    #[test]
    fn two_plus_two_is_four() {
        assert_eq!(evaluate("2+2").as_deref(), Some("4"));
    }

    #[test]
    fn precedence_and_parentheses_are_honoured() {
        assert_eq!(evaluate("2 * (3 + 4)").as_deref(), Some("14"));
        assert_eq!(evaluate("10 - 2 * 3").as_deref(), Some("4"));
    }

    #[test]
    fn decimals_are_supported_and_formatted_cleanly() {
        assert_eq!(evaluate("0.1 + 0.2").as_deref(), Some("0.3"));
        assert_eq!(evaluate("1 / 4").as_deref(), Some("0.25"));
        assert_eq!(evaluate("1 / 3").as_deref(), Some("0.3333333333"));
    }

    #[test]
    fn unary_minus_and_whitespace_are_supported() {
        assert_eq!(evaluate("-3 + 1").as_deref(), Some("-2"));
        assert_eq!(evaluate(" 12 / 3 ").as_deref(), Some("4"));
    }

    #[test]
    fn incomplete_division_by_zero_and_non_arithmetic_input_are_rejected() {
        assert_eq!(evaluate("2+"), None);
        assert_eq!(evaluate("2 2"), None);
        assert_eq!(evaluate("alert(1)"), None);
        assert_eq!(evaluate("1/0"), None);
        assert_eq!(evaluate(""), None);
    }

    #[test]
    fn deeply_nested_input_is_rejected_instead_of_overflowing() {
        let parens = "(".repeat(10_000) + "1" + &")".repeat(10_000);
        assert_eq!(evaluate(&parens), None);
        let unary = "-".repeat(10_000) + "1";
        assert_eq!(evaluate(&unary), None);
        let shallow = "(".repeat(50) + "1" + &")".repeat(50);
        assert_eq!(evaluate(&shallow).as_deref(), Some("1"));
    }

    #[test]
    fn a_bare_number_is_not_a_global_math_expression() {
        assert!(!is_expression("42"));
        assert!(is_expression("2+2"));
        assert!(is_expression("(1 + 2)"));
        assert!(!is_expression("red"));
    }
}
