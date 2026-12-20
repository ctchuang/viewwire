//! Calculator logic, independent of any UI.
//!
//! Works like a basic pocket calculator: operators apply left to right as
//! they are entered, with no precedence, and pressing an operator shows the
//! running result.

/// The most digits the display shows.
const MAX_DIGITS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Point,
    Operator(Operator),
    Equals,
    Clear,
    Negate,
    Percent,
}

#[derive(Debug)]
pub struct Engine {
    display: String,
    /// The left operand of the pending operator.
    stored: f64,
    pending: Option<Operator>,
    /// The next digit starts a new number instead of extending the display.
    replace_on_digit: bool,
    /// A number was entered since the last operator, so the next operator
    /// or equals has a right operand.
    has_operand: bool,
    error: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Engine::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Engine {
            display: "0".to_owned(),
            stored: 0.0,
            pending: None,
            replace_on_digit: true,
            has_operand: false,
            error: false,
        }
    }

    /// The text to show.
    pub fn display(&self) -> &str {
        &self.display
    }

    /// The operator waiting for its right operand, to highlight its key.
    pub fn selected_operator(&self) -> Option<Operator> {
        if self.has_operand { None } else { self.pending }
    }

    pub fn press(&mut self, key: Key) {
        if self.error {
            // After an error only a new number or clear does anything.
            *self = Engine::new();
            if !matches!(key, Key::Digit(_) | Key::Point) {
                return;
            }
        }
        match key {
            Key::Digit(digit) => self.digit(digit),
            Key::Point => self.point(),
            Key::Operator(operator) => self.operator(operator),
            Key::Equals => self.equals(),
            Key::Clear => *self = Engine::new(),
            Key::Negate => self.negate(),
            Key::Percent => {
                let value = self.value() / 100.0;
                self.show(value);
                self.has_operand = true;
                self.replace_on_digit = true;
            }
        }
    }

    fn digit(&mut self, digit: u8) {
        assert!(digit < 10, "not a digit: {digit}");
        self.begin_entry();
        if digit_count(&self.display) >= MAX_DIGITS {
            return;
        }
        let c = char::from(b'0' + digit);
        match self.display.as_str() {
            "0" => self.display = c.to_string(),
            "-0" => self.display = format!("-{c}"),
            _ => self.display.push(c),
        }
    }

    fn point(&mut self) {
        self.begin_entry();
        if !self.display.contains('.') && digit_count(&self.display) < MAX_DIGITS {
            self.display.push('.');
        }
    }

    fn begin_entry(&mut self) {
        if self.replace_on_digit {
            self.display = "0".to_owned();
            self.replace_on_digit = false;
        }
        self.has_operand = true;
    }

    fn operator(&mut self, operator: Operator) {
        match self.pending {
            Some(pending) if self.has_operand => {
                let Some(result) = self.calculate(pending) else {
                    return;
                };
                self.stored = result;
            }
            // Pressing a second operator in a row replaces the first.
            Some(_) => {}
            None => self.stored = self.value(),
        }
        self.pending = Some(operator);
        self.replace_on_digit = true;
        self.has_operand = false;
    }

    fn equals(&mut self) {
        if let Some(pending) = self.pending.take()
            && self.calculate(pending).is_none()
        {
            return;
        }
        self.replace_on_digit = true;
        self.has_operand = false;
    }

    fn negate(&mut self) {
        let awaiting_operand = self.pending.is_some() && !self.has_operand;
        if self.replace_on_digit && (awaiting_operand || self.display == "0") {
            // Starts entering a negative number: a right operand, or a first
            // number on a fresh or cleared display, which the next digit
            // must not replace.
            self.display = "-0".to_owned();
            self.replace_on_digit = false;
        } else if let Some(positive) = self.display.strip_prefix('-') {
            self.display = positive.to_owned();
        } else {
            self.display.insert(0, '-');
        }
        self.has_operand = true;
    }

    /// Applies `operator` to the stored value and the display, shows the
    /// result, and returns it, or shows an error and returns `None`.
    fn calculate(&mut self, operator: Operator) -> Option<f64> {
        let (left, right) = (self.stored, self.value());
        let result = match operator {
            Operator::Add => left + right,
            Operator::Subtract => left - right,
            Operator::Multiply => left * right,
            Operator::Divide if right == 0.0 => f64::NAN,
            Operator::Divide => left / right,
        };
        self.show(result);
        (!self.error).then_some(result)
    }

    fn show(&mut self, value: f64) {
        match format_number(value) {
            Some(text) => self.display = text,
            None => {
                *self = Engine::new();
                self.display = "Error".to_owned();
                self.error = true;
            }
        }
    }

    fn value(&self) -> f64 {
        self.display.parse().unwrap_or(0.0)
    }
}

fn digit_count(text: &str) -> usize {
    text.chars().filter(char::is_ascii_digit).count()
}

/// Formats a value in at most [`MAX_DIGITS`] digits, or returns `None` if it
/// does not fit or is not a number.
fn format_number(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let integer_digits = if value.abs() < 1.0 {
        1
    } else {
        value.abs().log10().floor() as usize + 1
    };
    if integer_digits > MAX_DIGITS {
        return None;
    }
    let decimals = MAX_DIGITS - integer_digits;
    let mut text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text == "-0" {
        text = "0".to_owned();
    }
    // Rounding can add a digit, as in 999999999.7.
    (digit_count(&text) <= MAX_DIGITS).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses keys written as characters and returns the display.
    fn run(keys: &str) -> String {
        let mut engine = Engine::new();
        for c in keys.chars() {
            let key = match c {
                '0'..='9' => Key::Digit(c as u8 - b'0'),
                '.' => Key::Point,
                '+' => Key::Operator(Operator::Add),
                '-' => Key::Operator(Operator::Subtract),
                '*' => Key::Operator(Operator::Multiply),
                '/' => Key::Operator(Operator::Divide),
                '=' => Key::Equals,
                'C' => Key::Clear,
                'n' => Key::Negate,
                '%' => Key::Percent,
                ' ' => continue,
                _ => panic!("unknown key {c}"),
            };
            engine.press(key);
        }
        engine.display().to_owned()
    }

    #[test]
    fn enters_numbers() {
        assert_eq!(run(""), "0");
        assert_eq!(run("007"), "7");
        assert_eq!(run("1.5"), "1.5");
        assert_eq!(run(".5"), "0.5");
        assert_eq!(run("1..2"), "1.2");
        assert_eq!(run("1234567890"), "123456789");
    }

    #[test]
    fn calculates() {
        assert_eq!(run("7*6="), "42");
        assert_eq!(run("1+2="), "3");
        assert_eq!(run("5-8="), "-3");
        assert_eq!(run("1/4="), "0.25");
        assert_eq!(run("0.1+0.2="), "0.3");
    }

    #[test]
    fn applies_operators_left_to_right_and_shows_running_result() {
        assert_eq!(run("2+3*"), "5");
        assert_eq!(run("2+3*4="), "20");
    }

    #[test]
    fn second_operator_replaces_first() {
        assert_eq!(run("6+*2="), "12");
    }

    #[test]
    fn equals_without_operand_uses_display() {
        assert_eq!(run("5+="), "10");
    }

    #[test]
    fn continues_from_result() {
        assert_eq!(run("2+3=*4="), "20");
        // A digit after equals starts over.
        assert_eq!(run("2+3=7"), "7");
    }

    #[test]
    fn rounds_to_display_width() {
        assert_eq!(run("2/3="), "0.66666667");
        assert_eq!(run("1/3*3="), "1");
    }

    #[test]
    fn negates() {
        assert_eq!(run("5n"), "-5");
        assert_eq!(run("5nn"), "5");
        assert_eq!(run("3+n2="), "1");
        assert_eq!(run("2*3=n"), "-6");
    }

    #[test]
    fn percent_divides_by_100() {
        assert_eq!(run("50%"), "0.5");
        assert_eq!(run("200+10%="), "200.1");
    }

    #[test]
    fn errors_on_division_by_zero_and_overflow() {
        assert_eq!(run("1/0="), "Error");
        assert_eq!(run("999999999+1="), "Error");
        assert_eq!(run("99999*99999="), "Error");
    }

    #[test]
    fn recovers_from_error() {
        assert_eq!(run("1/0=+"), "0");
        assert_eq!(run("1/0=4"), "4");
        assert_eq!(run("1/0=C"), "0");
    }

    #[test]
    fn clears() {
        assert_eq!(run("12+3C"), "0");
        assert_eq!(run("12+3C4="), "4");
    }

    #[test]
    fn selects_the_pending_operator_until_an_operand_is_entered() {
        let mut engine = Engine::new();
        engine.press(Key::Digit(2));
        engine.press(Key::Operator(Operator::Add));
        assert_eq!(engine.selected_operator(), Some(Operator::Add));
        engine.press(Key::Digit(3));
        assert_eq!(engine.selected_operator(), None);
        engine.press(Key::Equals);
        assert_eq!(engine.selected_operator(), None);
    }

    #[test]
    fn formats_numbers() {
        assert_eq!(format_number(0.0).as_deref(), Some("0"));
        assert_eq!(format_number(-0.0).as_deref(), Some("0"));
        assert_eq!(format_number(1e-12).as_deref(), Some("0"));
        assert_eq!(format_number(123456789.0).as_deref(), Some("123456789"));
        assert_eq!(format_number(999999999.7), None);
        assert_eq!(format_number(f64::NAN), None);
    }

    #[test]
    fn negating_zero_starts_a_negative_number() {
        assert_eq!(run("n5"), "-5");
        assert_eq!(run("n.5"), "-0.5");
        assert_eq!(run("12Cn7"), "-7");
        assert_eq!(run("n5+3="), "-2");
        // Twice cancels out.
        assert_eq!(run("nn5"), "5");
    }

    #[test]
    fn equals_again_keeps_the_result() {
        // Unlike some calculators, equals does not repeat the last
        // operation.
        assert_eq!(run("2+3=="), "5");
    }

    #[test]
    fn percent_of_the_display_can_be_the_right_operand() {
        assert_eq!(run("200+%="), "202");
    }

    #[test]
    fn an_operator_shows_an_error_too_and_a_digit_starts_over() {
        assert_eq!(run("1/0+"), "Error");
        assert_eq!(run("1/0+5"), "5");
    }

    #[test]
    fn errors_on_negative_overflow_and_rounds_at_the_edge() {
        assert_eq!(run("0-999999999-1="), "Error");
        assert_eq!(run("999999999*0.5="), "500000000");
    }

    #[test]
    fn entry_stops_at_the_digit_limit() {
        assert_eq!(run("0.123456789"), "0.12345678");
        // No point after nine digits: nothing could follow it.
        assert_eq!(run("123456789."), "123456789");
    }

    #[test]
    fn formats_numbers_at_the_edges_of_the_display() {
        assert_eq!(format_number(0.9999999999).as_deref(), Some("1"));
        assert_eq!(format_number(999999999.4).as_deref(), Some("999999999"));
        assert_eq!(format_number(-0.000000001).as_deref(), Some("0"));
        assert_eq!(format_number(-123.456).as_deref(), Some("-123.456"));
    }
}
