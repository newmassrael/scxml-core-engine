//! docs/SCE_TEST_PROFILE.md §4.7 (P7), §11.5: the duration a
//! `<sce:start-timer durationexpr>` computes from the suite's module
//! parameters, TTCN-3's `T.start(e)` with `e` an expression (ES 201 873-1
//! §12, §23.2).
//!
//! The expression is integers and the integer module parameters of the
//! component, joined by `+`, `-`, `*` and `/` and grouped by parentheses,
//! and its value is a number of seconds. It is computed exactly, as a
//! fraction, and rounded once: the fraction is brought to one numerator over
//! one denominator ([`ratio`]), which hold no division, and the duration is
//! the numerator's microseconds divided by the denominator, truncated toward
//! zero ([`microseconds`]). A denominator of zero is a division by zero and a
//! negative duration is a negative timer value; each is a dynamic error of
//! the run (P13), as each is in TTCN-3.
//!
//! The width of the arithmetic is decided where the component is read: every
//! part of the numerator and the denominator, and the numerator's
//! microseconds, stay within a signed 64-bit integer for every value of the
//! parameters' types ([`check_range`]), so every runtime computes them in one
//! `int64` and no value reaches past the microseconds the clock counts to.

use std::fmt;

use crate::nesting::Depth;

/// Microseconds in a second: the unit of the expression is the second, as a
/// TTCN-3 timer's is, and the clock counts microseconds (§3.3).
pub const MICROSECONDS_PER_SECOND: u32 = 1_000_000;

/// The largest value the arithmetic holds, a signed 64-bit integer's.
const LIMIT: u128 = i64::MAX as u128;

/// One operation of the expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    /// The operator as the expression, TTCN-3 and every backend write it.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
        }
    }
}

/// An expression of a duration, or a part of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// A decimal integer.
    Integer(u64),
    /// A module parameter of the component, by its name.
    Parameter(String),
    /// Two terms joined by an operator.
    Operation(Box<Term>, Operator, Box<Term>),
}

impl Term {
    fn operation(left: Term, operator: Operator, right: Term) -> Self {
        Self::Operation(Box::new(left), operator, Box::new(right))
    }

    /// The names of the module parameters the term reads, each once, in the
    /// order it first reads them.
    pub fn parameters(&self) -> Vec<&str> {
        let mut names = Vec::new();
        self.each_parameter(&mut names);
        names
    }

    fn each_parameter<'a>(&'a self, names: &mut Vec<&'a str>) {
        match self {
            Self::Integer(_) => {}
            Self::Parameter(name) => {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            Self::Operation(left, _, right) => {
                left.each_parameter(names);
                right.each_parameter(names);
            }
        }
    }

    /// The term with each integer written by `integer` and each parameter by
    /// `parameter`, and each operation that is an operand of another in
    /// parentheses, so no reader's precedence decides its grouping. The whole
    /// term has none: it is written where a whole expression stands, an
    /// argument of a call, and rustc refuses parentheses there as unused.
    pub fn write<E>(
        &self,
        integer: &dyn Fn(u64) -> String,
        parameter: &mut dyn FnMut(&str) -> Result<String, E>,
    ) -> Result<String, E> {
        Ok(match self {
            Self::Integer(value) => integer(*value),
            Self::Parameter(name) => parameter(name)?,
            Self::Operation(left, operator, right) => format!(
                "{} {} {}",
                left.write_operand(integer, parameter)?,
                operator.symbol(),
                right.write_operand(integer, parameter)?
            ),
        })
    }

    /// The term as [`Self::write`] writes it, as an operand of an operation:
    /// an operation in parentheses.
    fn write_operand<E>(
        &self,
        integer: &dyn Fn(u64) -> String,
        parameter: &mut dyn FnMut(&str) -> Result<String, E>,
    ) -> Result<String, E> {
        let written = self.write(integer, parameter)?;
        Ok(match self {
            Self::Operation(..) => format!("({written})"),
            Self::Integer(_) | Self::Parameter(_) => written,
        })
    }
}

impl fmt::Display for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::Parameter(name) => f.write_str(name),
            Self::Operation(left, operator, right) => {
                write!(f, "({left} {} {right})", operator.symbol())
            }
        }
    }
}

/// `text` read as an expression of a duration: integers and names joined by
/// `+`, `-`, `*` and `/`, the latter two binding tighter, each operator
/// grouping to the left, and parentheses. The error says what was found where
/// something else was expected.
pub fn parse(text: &str) -> Result<Term, String> {
    let tokens = tokens(text)?;
    let mut reader = Reader {
        tokens,
        at: 0,
        depth: Depth::default(),
    };
    let term = reader.sum()?;
    match reader.tokens.get(reader.at) {
        None => Ok(term),
        Some(token) => Err(format!("'{token}' after the end of the expression")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Integer(u64),
    Name(String),
    Punct(char),
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(value) => write!(f, "{value}"),
            Self::Name(name) => f.write_str(name),
            Self::Punct(c) => write!(f, "{c}"),
        }
    }
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_ascii_whitespace() {
            at += 1;
        } else if c.is_ascii_digit() {
            let start = at;
            while chars.get(at).is_some_and(char::is_ascii_digit) {
                at += 1;
            }
            let digits: String = chars[start..at].iter().collect();
            let value = digits
                .parse::<u64>()
                .map_err(|_| format!("the integer {digits} is past 2^64 - 1"))?;
            tokens.push(Token::Integer(value));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = at;
            while chars
                .get(at)
                .is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                at += 1;
            }
            tokens.push(Token::Name(chars[start..at].iter().collect()));
        } else if "+-*/()".contains(c) {
            tokens.push(Token::Punct(c));
            at += 1;
        } else {
            return Err(format!(
                "'{c}' is no part of an expression of integers, module parameters, +, -, *, / \
                 and parentheses"
            ));
        }
    }
    Ok(tokens)
}

/// Why an expression that nests too deep is not read.
fn nested() -> String {
    crate::nesting::too_deep("the expression nests")
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
    /// How deep what it reads nests.
    depth: Depth,
}

impl Reader {
    /// `left operator right`, holding every operand read since `mark`.
    fn operation(
        &mut self,
        mark: usize,
        left: Term,
        operator: Operator,
        right: Term,
    ) -> Result<Term, String> {
        self.depth.close(mark).map_err(|_| nested())?;
        Ok(Term::operation(left, operator, right))
    }

    fn eat(&mut self, punct: char) -> bool {
        let found = self.tokens.get(self.at) == Some(&Token::Punct(punct));
        if found {
            self.at += 1;
        }
        found
    }

    fn sum(&mut self) -> Result<Term, String> {
        let mark = self.depth.mark();
        let mut term = self.product()?;
        loop {
            let operator = if self.eat('+') {
                Operator::Add
            } else if self.eat('-') {
                Operator::Subtract
            } else {
                return Ok(term);
            };
            let right = self.product()?;
            term = self.operation(mark, term, operator, right)?;
        }
    }

    fn product(&mut self) -> Result<Term, String> {
        let mark = self.depth.mark();
        let mut term = self.factor()?;
        loop {
            let operator = if self.eat('*') {
                Operator::Multiply
            } else if self.eat('/') {
                Operator::Divide
            } else {
                return Ok(term);
            };
            let right = self.factor()?;
            term = self.operation(mark, term, operator, right)?;
        }
    }

    fn factor(&mut self) -> Result<Term, String> {
        if self.eat('(') {
            self.depth.enter().map_err(|_| nested())?;
            let term = self.sum()?;
            self.depth.leave();
            return if self.eat(')') {
                Ok(term)
            } else {
                Err(self.expected("')'"))
            };
        }
        let term = match self.tokens.get(self.at) {
            Some(Token::Integer(value)) => Term::Integer(*value),
            Some(Token::Name(name)) => Term::Parameter(name.clone()),
            _ => return Err(self.expected("an integer, a module parameter or '('")),
        };
        self.at += 1;
        // An operand holds nothing: `self.depth` counts it with no height.
        self.depth.close(self.depth.mark()).map_err(|_| nested())?;
        Ok(term)
    }

    fn expected(&self, what: &str) -> String {
        match self.tokens.get(self.at) {
            Some(token) => format!("{what} expected, '{token}' found"),
            None => format!("{what} expected, the end found"),
        }
    }
}

/// An expression as one numerator over one denominator, neither of which
/// divides: the fraction its value is, before any rounding. `denominator` is
/// `None` where it is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ratio {
    pub numerator: Term,
    pub denominator: Option<Term>,
}

/// `term` times `by`, where `None` is one.
fn scaled(term: Term, by: Option<Term>) -> Term {
    match by {
        Some(by) => Term::operation(term, Operator::Multiply, by),
        None => term,
    }
}

/// `left` times `right`, where `None` is one.
fn times(left: Option<Term>, right: Option<Term>) -> Option<Term> {
    match left {
        Some(left) => Some(scaled(left, right)),
        None => right,
    }
}

/// `term` as its fraction: a/b + c/d is (a*d + c*b) / (b*d), a/b - c/d is
/// (a*d - c*b) / (b*d), a/b * c/d is (a*c) / (b*d) and a/b / c/d is
/// (a*d) / (b*c), each part that is one left out. A divisor of zero makes the
/// denominator zero, so a division by zero anywhere in the expression is the
/// one denominator's zero.
pub fn ratio(term: &Term) -> Ratio {
    let Term::Operation(left, operator, right) = term else {
        return Ratio {
            numerator: term.clone(),
            denominator: None,
        };
    };
    let Ratio {
        numerator: a,
        denominator: b,
    } = ratio(left);
    let Ratio {
        numerator: c,
        denominator: d,
    } = ratio(right);
    match operator {
        Operator::Add | Operator::Subtract => Ratio {
            numerator: Term::operation(scaled(a, d.clone()), *operator, scaled(c, b.clone())),
            denominator: times(b, d),
        },
        Operator::Multiply => Ratio {
            numerator: Term::operation(a, Operator::Multiply, c),
            denominator: times(b, d),
        },
        Operator::Divide => Ratio {
            numerator: scaled(a, d),
            denominator: times(b, Some(c)),
        },
    }
}

/// The largest magnitude `term` reaches for every value of the parameters,
/// each of which `magnitude` answers, or `None` past `u128` or for a
/// parameter it does not answer.
fn reach(term: &Term, magnitude: &dyn Fn(&str) -> Option<u128>) -> Option<u128> {
    match term {
        Term::Integer(value) => Some(u128::from(*value)),
        Term::Parameter(name) => magnitude(name),
        Term::Operation(left, operator, right) => {
            let (left, right) = (reach(left, magnitude)?, reach(right, magnitude)?);
            match operator {
                Operator::Add | Operator::Subtract => left.checked_add(right),
                Operator::Multiply | Operator::Divide => left.checked_mul(right),
            }
        }
    }
}

/// Whether every part of `term` stays within [`LIMIT`]: the part that may
/// not, as written, where one may not.
fn within(term: &Term, magnitude: &dyn Fn(&str) -> Option<u128>) -> Result<u128, String> {
    if let Term::Operation(left, _, right) = term {
        within(left, magnitude)?;
        within(right, magnitude)?;
    }
    match reach(term, magnitude) {
        Some(reached) if reached <= LIMIT => Ok(reached),
        _ => Err(term.to_string()),
    }
}

/// docs/SCE_TEST_PROFILE.md §4.7: the numerator and the denominator of
/// `ratio`, every part of each, and the numerator's microseconds stay within
/// a signed 64-bit integer for every value of the parameters, whose largest
/// magnitude `magnitude` answers. The error names the part that may pass
/// it.
pub fn check_range(ratio: &Ratio, magnitude: &dyn Fn(&str) -> Option<u128>) -> Result<(), String> {
    let numerator = within(&ratio.numerator, magnitude)?;
    if let Some(denominator) = &ratio.denominator {
        within(denominator, magnitude)?;
    }
    if numerator
        .checked_mul(u128::from(MICROSECONDS_PER_SECOND))
        .is_none_or(|micros| micros > LIMIT)
    {
        return Err(format!("{} seconds in microseconds", ratio.numerator));
    }
    Ok(())
}

/// What makes the duration of an expression no duration, a dynamic error of
/// the run (P13).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The expression divides by zero.
    DividesByZero,
    /// The duration is negative, this many microseconds.
    Negative(i64),
}

/// The duration `ratio` computes, in microseconds, with `value` the value of
/// each parameter: the numerator's microseconds divided by the denominator,
/// truncated toward zero, as every runtime computes it from the two
/// (`start_timer_seconds` and its spellings). A range [`check_range`]
/// accepted keeps every step within `i64`.
pub fn microseconds(ratio: &Ratio, value: &dyn Fn(&str) -> i64) -> Result<i64, Fault> {
    let numerator = evaluate(&ratio.numerator, value);
    let denominator = ratio
        .denominator
        .as_ref()
        .map_or(1, |denominator| evaluate(denominator, value));
    seconds_in_microseconds(numerator, denominator)
}

/// `numerator` / `denominator` seconds in microseconds, truncated toward zero.
pub fn seconds_in_microseconds(numerator: i64, denominator: i64) -> Result<i64, Fault> {
    if denominator == 0 {
        return Err(Fault::DividesByZero);
    }
    let micros = numerator * i64::from(MICROSECONDS_PER_SECOND) / denominator;
    if micros < 0 {
        return Err(Fault::Negative(micros));
    }
    Ok(micros)
}

fn evaluate(term: &Term, value: &dyn Fn(&str) -> i64) -> i64 {
    match term {
        Term::Integer(integer) => i64::try_from(*integer).expect("a checked integer fits i64"),
        Term::Parameter(name) => value(name),
        Term::Operation(left, operator, right) => {
            let (left, right) = (evaluate(left, value), evaluate(right, value));
            match operator {
                Operator::Add => left + right,
                Operator::Subtract => left - right,
                Operator::Multiply => left * right,
                Operator::Divide => unreachable!("a ratio's parts do not divide"),
            }
        }
    }
}

/// docs/SCE_TEST_PROFILE.md §9.2 E10: the argument of TTCN-3's `T.start`
/// that is the duration `ratio` computes. TTCN-3's integers are unbounded
/// and its integer division truncates toward zero, so the numerator's
/// microseconds over the denominator is the duration every runtime computes,
/// a division by zero and a negative timer value are the dynamic errors the
/// runtimes raise, and `int2float` of it over a million is the float of
/// seconds the timer takes, which reads back as the same microseconds.
pub fn ttcn3(ratio: &Ratio) -> String {
    let micros = format!("{} * {MICROSECONDS_PER_SECOND}", ratio.numerator);
    match &ratio.denominator {
        Some(denominator) => {
            format!("int2float({micros} / {denominator}) / {MICROSECONDS_PER_SECOND}.0")
        }
        None => format!("int2float({micros}) / {MICROSECONDS_PER_SECOND}.0"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn magnitudes(name: &str) -> Option<u128> {
        match name {
            "lease" => Some(u128::from(u32::MAX)),
            "per" => Some(u128::from(u8::MAX)),
            "huge" => Some(u128::from(u64::MAX)),
            _ => None,
        }
    }

    /// An expression reads with `*` and `/` binding tighter than `+` and
    /// `-`, each to the left, and parentheses grouping; what is no such
    /// expression is refused with what was found.
    #[test]
    fn an_expression_reads_with_the_precedence_of_arithmetic() {
        let read = |text: &str| parse(text).map(|term| term.to_string());
        assert_eq!(read("lease * 3 / 2").as_deref(), Ok("((lease * 3) / 2)"));
        assert_eq!(
            read("lease - per * 2").as_deref(),
            Ok("(lease - (per * 2))")
        );
        assert_eq!(
            read(" (lease - per) / 2 ").as_deref(),
            Ok("((lease - per) / 2)")
        );
        assert_eq!(read("a - b - c").as_deref(), Ok("((a - b) - c)"));
        assert_eq!(
            read("lease /"),
            Err("an integer, a module parameter or '(' expected, the end found".to_string())
        );
        assert_eq!(
            read("lease per"),
            Err("'per' after the end of the expression".to_string())
        );
        assert!(read("1.5 * lease").is_err());
        assert!(read("-lease").is_err());
    }

    /// A fraction is brought to one numerator over one denominator, and the
    /// duration is computed from the two exactly, then truncated once.
    #[test]
    fn a_duration_is_its_exact_fraction_truncated_once() {
        let values = |name: &str| match name {
            "lease" => 10,
            "per" => 3,
            "none" => 0,
            _ => unreachable!(),
        };
        let micros = |text: &str| microseconds(&ratio(&parse(text).unwrap()), &values);
        assert_eq!(micros("lease / per"), Ok(3_333_333));
        assert_eq!(micros("lease * 3 / 2"), Ok(15_000_000));
        // Exact before the rounding: 10/3 * 3 is 10 seconds, not 9.999999.
        assert_eq!(micros("lease / per * per"), Ok(10_000_000));
        assert_eq!(micros("lease / per + lease / per"), Ok(6_666_666));
        assert_eq!(micros("lease / none"), Err(Fault::DividesByZero));
        assert_eq!(micros("lease / (per - 3) * 0"), Err(Fault::DividesByZero));
        assert_eq!(micros("per - lease"), Err(Fault::Negative(-7_000_000)));
        // A negative fraction of less than a microsecond truncates to zero.
        assert_eq!(micros("(per - lease) / 10000000"), Ok(0));
        assert_eq!(
            ratio(&parse("lease / per * per").unwrap()),
            Ratio {
                numerator: parse("lease * per").unwrap(),
                denominator: Some(Term::Parameter("per".to_string())),
            }
        );
    }

    /// An expression whose parts may pass a signed 64-bit integer for some
    /// value of its parameters' types is refused, by the part that may.
    #[test]
    fn a_duration_that_may_pass_the_clock_is_refused_by_its_part() {
        let check = |text: &str| check_range(&ratio(&parse(text).unwrap()), &magnitudes);
        assert_eq!(check("lease / per"), Ok(()));
        assert_eq!(check("lease * 3 / 2"), Ok(()));
        assert_eq!(check("huge / per"), Err("huge".to_string()));
        assert_eq!(
            check("lease * lease * lease"),
            Err("(lease * lease)".to_string())
        );
        assert_eq!(
            check("lease * 100000"),
            Err("(lease * 100000) seconds in microseconds".to_string())
        );
        assert_eq!(check("lease / unknown"), Err("unknown".to_string()));
    }

    /// A term is written whole with no parentheses around it, and each
    /// operation inside another in its own: with none there, the operator
    /// beside it would take its operand.
    #[test]
    fn an_operation_is_in_parentheses_only_inside_another() {
        let written = |text: &str| {
            parse(text)
                .unwrap()
                .write(&|value| format!("{value}L"), &mut |name| -> Result<
                    String,
                    String,
                > {
                    Ok(name.to_uppercase())
                })
        };
        assert_eq!(written("lease"), Ok("LEASE".to_string()));
        assert_eq!(written("lease * 3"), Ok("LEASE * 3L".to_string()));
        assert_eq!(
            written("(per - lease) * 3 - (1 + per)"),
            Ok("((PER - LEASE) * 3L) - (1L + PER)".to_string())
        );
    }

    /// The export writes the numerator's microseconds over the denominator in
    /// TTCN-3's integers, as the float of seconds a timer takes.
    #[test]
    fn a_duration_is_exported_as_its_fraction_in_microseconds() {
        let exported = |text: &str| ttcn3(&ratio(&parse(text).unwrap()));
        assert_eq!(
            exported("lease / per"),
            "int2float(lease * 1000000 / per) / 1000000.0"
        );
        assert_eq!(
            exported("lease * 3 / 2"),
            "int2float((lease * 3) * 1000000 / 2) / 1000000.0"
        );
        assert_eq!(
            exported("lease - per"),
            "int2float((lease - per) * 1000000) / 1000000.0"
        );
    }
}
