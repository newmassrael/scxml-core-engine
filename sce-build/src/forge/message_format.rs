// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Unicode MessageFormat 2 (UTS #35, Part 9), the language each entry of a message
//! catalog is written in (docs/adr/0158, D2 and D3).
//!
//! [`read`] reads one message by the specification's grammar and holds it to the rules of a
//! valid message. What it answers is the data model of the specification: declarations, then
//! one pattern or a choice among variants, with every escape read. What it refuses is a
//! [`Refused`]: a syntax error, the first there is, or every data model error the message has,
//! each where it is. What a function is, which options it takes and whether a variable is an
//! argument of the message are no question of the language, and are asked of the message by its
//! reader.
//!
//! The grammar is the specification's `message.abnf` at the version `unicode/pin.toml` names, one
//! function to a rule. It needs one character of lookahead but where white space separates what
//! follows from what may only follow it directly, where the reader goes back to the end of what
//! it read. No rule reaches itself, so a message of any length is read in a loop.
//!
//! One text the grammar reads two ways is read the way the specification's prose says: a mark
//! of direction before a message is no text of it where a `.` or a `{{` follows, so a misspelled
//! keyword is an error behind a mark as it is without one.

use std::fmt;

/// A message, as the data model of the specification holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// What the message declares, in the order it is written.
    pub declarations: Vec<Declaration>,
    pub body: Body,
}

/// What a message formats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// One pattern.
    Pattern(Pattern),
    /// The pattern of the variant its selectors choose.
    Select(Select),
}

/// A choice among variants (`.match`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Select {
    /// The variables the choice reads, one at least.
    pub selectors: Vec<Variable>,
    /// The variants in the order they are written, one at least.
    pub variants: Vec<Variant>,
}

/// One variant of a choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    /// The keys, one to a selector in a valid message.
    pub keys: Vec<Key>,
    pub pattern: Pattern,
    /// Where its first key begins.
    pub at: usize,
}

/// What a variant asks of one selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// A value, in Normalization Form C, which is what the specification compares keys in.
    Literal(String),
    /// The catch-all `*`.
    Any,
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Literal(value) => f.write_str(value),
            Key::Any => f.write_str("*"),
        }
    }
}

/// A variable a message gives a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declaration {
    /// `.input`: an argument of the message, which the expression reads and may give a function.
    Input {
        variable: Variable,
        function: Option<Function>,
    },
    /// `.local`: a name for what an expression answers.
    Local {
        variable: Variable,
        value: Expression,
    },
}

impl Declaration {
    /// The variable it declares.
    pub fn variable(&self) -> &Variable {
        match self {
            Declaration::Input { variable, .. } | Declaration::Local { variable, .. } => variable,
        }
    }

    /// The function its value is of, where one is written.
    pub fn function(&self) -> Option<&Function> {
        match self {
            Declaration::Input { function, .. } => function.as_ref(),
            Declaration::Local { value, .. } => value.function.as_ref(),
        }
    }
}

/// What a message shows: text and placeholders, in order, no two texts in a row and none empty.
pub type Pattern = Vec<Part>;

/// A part of a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Text, its escapes read.
    Text(String),
    Expression(Expression),
    Markup(Markup),
}

/// What a placeholder or a declaration gives the value of: an operand, a function of one, or a
/// function of none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    pub operand: Option<Value>,
    pub function: Option<Function>,
    pub attributes: Vec<Attribute>,
    /// Where its `{` is.
    pub at: usize,
}

/// A value as a message writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The characters a literal is, quoted or not, which the specification tells apart nowhere.
    Literal(String),
    Variable(Variable),
}

/// A variable by its name, in Normalization Form C and without its `$`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    /// Where its `$` is.
    pub at: usize,
}

/// A function and its options, without its `:`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: Identifier,
    pub options: Vec<NamedOption>,
    /// Where its `:` is.
    pub at: usize,
}

/// One option of a function or of a markup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedOption {
    pub name: Identifier,
    pub value: Value,
    /// Where its name begins.
    pub at: usize,
}

/// A note for whoever reads the message, which formats nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: Identifier,
    pub value: Option<String>,
}

/// Markup, a placeholder that is no text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    pub kind: MarkupKind,
    pub name: Identifier,
    pub options: Vec<NamedOption>,
    pub attributes: Vec<Attribute>,
    /// Where its `{` is.
    pub at: usize,
}

/// Which of its three forms a markup is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkupKind {
    /// `{#b}`
    Open,
    /// `{#img/}`
    Standalone,
    /// `{/b}`
    Close,
}

/// The name of a function, an option, a markup or an attribute, in Normalization Form C.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Identifier {
    pub namespace: Option<String>,
    pub name: String,
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.namespace {
            Some(namespace) => write!(f, "{namespace}:{}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// Why a text is no message, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The byte of the text the refusal is about.
    pub at: usize,
    pub error: MessageError,
}

/// What of the specification a text breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageError {
    /// The grammar reads no further.
    Syntax { expected: &'static str },
    /// A variant with more keys or fewer than there are selectors.
    VariantKeyMismatch { keys: usize, selectors: usize },
    /// No variant takes every value: one whose every key is `*`.
    MissingFallbackVariant,
    /// A selector no declaration gives a function.
    MissingSelectorAnnotation { selector: String },
    /// A declaration of a variable that is declared, or was read, before it.
    DuplicateDeclaration { variable: String },
    /// Two options of one name on one function or markup.
    DuplicateOptionName { option: String },
    /// Two variants of the same keys.
    DuplicateVariant { keys: String },
}

impl MessageError {
    /// The name the specification gives the error.
    pub fn name(&self) -> &'static str {
        match self {
            MessageError::Syntax { .. } => "Syntax Error",
            MessageError::VariantKeyMismatch { .. } => "Variant Key Mismatch",
            MessageError::MissingFallbackVariant => "Missing Fallback Variant",
            MessageError::MissingSelectorAnnotation { .. } => "Missing Selector Annotation",
            MessageError::DuplicateDeclaration { .. } => "Duplicate Declaration",
            MessageError::DuplicateOptionName { .. } => "Duplicate Option Name",
            MessageError::DuplicateVariant { .. } => "Duplicate Variant",
        }
    }
}

impl fmt::Display for MessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.name())?;
        match self {
            MessageError::Syntax { expected } => write!(f, "{expected} is expected here"),
            MessageError::VariantKeyMismatch { keys, selectors } => write!(
                f,
                "a variant has one key for each selector, and this one has {keys} where .match \
                 names {selectors}"
            ),
            MessageError::MissingFallbackVariant => f.write_str(
                "no variant has * for every key, so a value the others leave out has no text",
            ),
            MessageError::MissingSelectorAnnotation { selector } => write!(
                f,
                "the selector ${selector} is declared with no function, and only a function \
                 says how a value is matched against a key"
            ),
            MessageError::DuplicateDeclaration { variable } => write!(
                f,
                "${variable} is declared here, and is declared or read already, by this \
                 declaration or one before it"
            ),
            MessageError::DuplicateOptionName { option } => {
                write!(f, "the option {option} is given twice")
            }
            MessageError::DuplicateVariant { keys } => {
                write!(f, "a variant before this one has the keys {keys} too")
            }
        }
    }
}

/// Reads `text` as one message.
///
/// # Errors
///
/// The syntax error the text has first, or every data model error of a text the grammar reads,
/// in the order of where each is.
pub fn read(text: &str) -> Result<Message, Vec<Refused>> {
    let message = Reader { text, at: 0 }
        .message()
        .map_err(|refused| vec![refused])?;
    let mut refused = data_model_errors(&message);
    if refused.is_empty() {
        return Ok(message);
    }
    refused.sort_by_key(|refused| refused.at);
    Err(refused)
}

// ── The grammar ─────────────────────────────────────────────────

/// White space: the rule `ws`.
fn is_white_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\u{3000}')
}

/// A mark or an isolate of direction: the rule `bidi`.
fn is_direction_mark(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{2066}'..='\u{2069}'
    )
}

/// What a name begins with: the rule `name-start`, which past ASCII is every character that is
/// no control, no white space, no mark of direction and no noncharacter.
fn is_name_start(c: char) -> bool {
    match c {
        '+' | '_' => true,
        '\0'..='\u{7F}' => c.is_ascii_alphabetic(),
        '\u{80}'..='\u{A0}'
        | '\u{061C}'
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{200E}'
        | '\u{200F}'
        | '\u{2028}'..='\u{202F}'
        | '\u{205F}'
        | '\u{2066}'..='\u{2069}'
        | '\u{3000}'
        | '\u{FDD0}'..='\u{FDEF}' => false,
        _ => u32::from(c) & 0xFFFE != 0xFFFE,
    }
}

/// What a name goes on with, and what an unquoted literal is made of: the rule `name-char`.
fn is_name_char(c: char) -> bool {
    is_name_start(c) || c.is_ascii_digit() || matches!(c, '-' | '.')
}

/// `text` in Normalization Form C, in which two texts of a message are compared.
pub(crate) fn nfc(text: &str) -> String {
    let mut formed = String::with_capacity(text.len());
    match sce_rust_regexp::nfc(text, &mut formed) {
        Ok(()) => formed,
        Err(fmt::Error) => unreachable!("a String takes every text"),
    }
}

/// What a run of optional space held.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Space {
    /// White space, so what follows is separated from what came before.
    Some,
    /// Nothing, or marks of direction alone.
    None,
}

/// A message being read: the text, and where the next character to read is.
struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.text[self.at..].starts_with(prefix)
    }

    /// Reads `written` where it is what comes next.
    fn take(&mut self, written: &str) -> bool {
        let taken = self.starts_with(written);
        if taken {
            self.at += written.len();
        }
        taken
    }

    fn expect(&mut self, written: &str, expected: &'static str) -> Result<(), Refused> {
        if self.take(written) {
            Ok(())
        } else {
            Err(self.refused(expected))
        }
    }

    /// The characters `is` holds of, from here to the first it does not.
    fn run(&mut self, is: impl Fn(char) -> bool) -> &str {
        let from = self.at;
        let rest = &self.text[from..];
        self.at += rest.find(|c: char| !is(c)).unwrap_or(rest.len());
        &self.text[from..self.at]
    }

    /// The refusal of what comes next where `expected` may stand alone.
    fn refused(&self, expected: &'static str) -> Refused {
        Refused {
            at: self.at,
            error: MessageError::Syntax { expected },
        }
    }

    /// `o = *(ws / bidi)`, with whether it is an `s = *bidi ws o` too.
    fn space(&mut self) -> Space {
        let run = self.run(|c| is_white_space(c) || is_direction_mark(c));
        if run.contains(is_white_space) {
            Space::Some
        } else {
            Space::None
        }
    }

    /// `message = simple-message / complex-message`.
    fn message(&mut self) -> Result<Message, Refused> {
        self.space();
        if self.starts_with(".") || self.starts_with("{{") {
            return self.complex();
        }
        // The space before a simple message is text of it.
        self.at = 0;
        let pattern = self.pattern()?;
        if self.at < self.text.len() {
            return Err(self.refused("an escape \\} for a } that is text"));
        }
        Ok(Message {
            declarations: Vec::new(),
            body: Body::Pattern(pattern),
        })
    }

    /// `*(declaration o) complex-body o`, the space before it read.
    fn complex(&mut self) -> Result<Message, Refused> {
        let mut declarations = Vec::new();
        let body = loop {
            if self.take(".input") {
                declarations.push(self.input()?);
            } else if self.take(".local") {
                declarations.push(self.local()?);
            } else if self.take(".match") {
                break Body::Select(self.select()?);
            } else if self.starts_with("{{") {
                break Body::Pattern(self.quoted_pattern()?);
            } else {
                return Err(self.refused("a declaration, .match or a pattern in {{ and }}"));
            }
            self.space();
        };
        self.space();
        if self.at < self.text.len() {
            return Err(self.refused("the end of the message"));
        }
        Ok(Message { declarations, body })
    }

    /// `input o variable-expression`, the keyword read.
    fn input(&mut self) -> Result<Declaration, Refused> {
        self.space();
        let open = self.at;
        self.expect("{", "the variable of the .input, in { and },")?;
        self.space();
        if self.peek() != Some('$') {
            return Err(self.refused("the variable of the .input, its $ first,"));
        }
        let Expression {
            operand, function, ..
        } = self.expression(open)?;
        match operand {
            Some(Value::Variable(variable)) => Ok(Declaration::Input { variable, function }),
            Some(Value::Literal(_)) | None => {
                unreachable!("an expression that begins with a $ is of a variable")
            }
        }
    }

    /// `local s variable o "=" o expression`, the keyword read.
    fn local(&mut self) -> Result<Declaration, Refused> {
        if self.space() == Space::None {
            return Err(self.refused("a space after .local"));
        }
        let variable = self.variable()?;
        self.space();
        self.expect("=", "the = of the .local")?;
        self.space();
        let open = self.at;
        self.expect("{", "the value of the .local, in { and },")?;
        self.space();
        if matches!(self.peek(), Some('#' | '/')) {
            return Err(self.refused("a value, which markup is not,"));
        }
        let value = self.expression(open)?;
        Ok(Declaration::Local { variable, value })
    }

    /// `1*(s selector) s variant *(o variant)`, the keyword read.
    fn select(&mut self) -> Result<Select, Refused> {
        let mut selectors = Vec::new();
        loop {
            if self.space() == Space::None {
                return Err(self.refused("a space"));
            }
            if self.peek() != Some('$') {
                break;
            }
            selectors.push(self.variable()?);
        }
        if selectors.is_empty() {
            return Err(self.refused("a variable to select by, its $ first,"));
        }
        let mut variants = vec![self.variant()?];
        loop {
            self.space();
            if self.at == self.text.len() {
                return Ok(Select {
                    selectors,
                    variants,
                });
            }
            variants.push(self.variant()?);
        }
    }

    /// `key *(s key) o quoted-pattern`.
    fn variant(&mut self) -> Result<Variant, Refused> {
        let at = self.at;
        let mut keys = vec![self.key()?];
        loop {
            let space = self.space();
            if self.starts_with("{{") {
                let pattern = self.quoted_pattern()?;
                return Ok(Variant { keys, pattern, at });
            }
            if space == Space::None {
                return Err(self.refused("a space, or the pattern of the variant in {{ and }},"));
            }
            keys.push(self.key()?);
        }
    }

    /// `literal / "*"`.
    fn key(&mut self) -> Result<Key, Refused> {
        if self.take("*") {
            return Ok(Key::Any);
        }
        match self.literal()? {
            Some(value) => Ok(Key::Literal(nfc(&value))),
            None => Err(self.refused("a key: a literal or *,")),
        }
    }

    /// `"{{" pattern "}}"`.
    fn quoted_pattern(&mut self) -> Result<Pattern, Refused> {
        self.expect("{{", "a pattern in {{ and }}")?;
        let pattern = self.pattern()?;
        self.expect("}}", "the }} that ends the pattern")?;
        Ok(pattern)
    }

    /// `*(text-char / escaped-char / placeholder)`, to a `}` or the end of the text.
    fn pattern(&mut self) -> Result<Pattern, Refused> {
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            let read = self.run(|c| !matches!(c, '\0' | '\\' | '{' | '}'));
            text.push_str(read);
            match self.peek() {
                Some('\\') => text.push(self.escaped()?),
                Some('{') => {
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    parts.push(self.placeholder()?);
                }
                Some('}') | None => break,
                Some(_) => return Err(self.refused("a character other than U+0000")),
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(parts)
    }

    /// `escaped-char = backslash ( backslash / "{" / "|" / "}" )`, the backslash next.
    fn escaped(&mut self) -> Result<char, Refused> {
        self.expect("\\", "a \\")?;
        match self.peek() {
            Some(c @ ('\\' | '{' | '|' | '}')) => {
                self.at += c.len_utf8();
                Ok(c)
            }
            _ => Err(self.refused("one of \\ { | } after the \\")),
        }
    }

    /// `placeholder = expression / markup`, its `{` next.
    fn placeholder(&mut self) -> Result<Part, Refused> {
        let open = self.at;
        self.expect("{", "a placeholder")?;
        self.space();
        if self.take("#") {
            self.markup(open, MarkupKind::Open)
        } else if self.take("/") {
            self.markup(open, MarkupKind::Close)
        } else {
            Ok(Part::Expression(self.expression(open)?))
        }
    }

    /// What follows `"{" o` in a `literal-expression`, a `variable-expression` or a
    /// `function-expression`, the `{` at `open`.
    fn expression(&mut self, open: usize) -> Result<Expression, Refused> {
        let mut separated = Space::Some;
        let operand = match self.peek() {
            Some(':') => None,
            Some('$') => Some(Value::Variable(self.variable()?)),
            _ => match self.literal()? {
                Some(value) => Some(Value::Literal(value)),
                None => return Err(self.refused("a variable, a literal or a function")),
            },
        };
        if operand.is_some() {
            separated = self.space();
        }
        let function = if separated == Space::Some && self.peek() == Some(':') {
            let function = self.function()?;
            separated = self.space();
            Some(function)
        } else {
            None
        };
        let attributes = self.attributes(separated)?;
        self.expect("}", "a space, or the } that ends the placeholder,")?;
        Ok(Expression {
            operand,
            function,
            attributes,
            at: open,
        })
    }

    /// What follows `"{" o "#"` or `"{" o "/"` in a `markup`, the `{` at `open`.
    fn markup(&mut self, open: usize, kind: MarkupKind) -> Result<Part, Refused> {
        let name = self.identifier("the name of the markup")?;
        let options = self.options()?;
        let separated = self.space();
        let attributes = self.attributes(separated)?;
        let kind = if kind == MarkupKind::Open && self.take("/") {
            MarkupKind::Standalone
        } else {
            kind
        };
        self.expect("}", "a space, or the } that ends the markup,")?;
        Ok(Part::Markup(Markup {
            kind,
            name,
            options,
            attributes,
            at: open,
        }))
    }

    /// `function = ":" identifier *(s option)`, its `:` next.
    fn function(&mut self) -> Result<Function, Refused> {
        let at = self.at;
        self.expect(":", "a function")?;
        let name = self.identifier("the name of the function")?;
        let options = self.options()?;
        Ok(Function { name, options, at })
    }

    /// `*(s option)`, to the end of the last option.
    fn options(&mut self) -> Result<Vec<NamedOption>, Refused> {
        let mut options = Vec::new();
        loop {
            let end = self.at;
            let separated = self.space();
            if separated == Space::None || !self.peek().is_some_and(is_name_start) {
                self.at = end;
                return Ok(options);
            }
            let at = self.at;
            let name = self.identifier("the name of an option")?;
            self.space();
            self.expect("=", "the = of the option")?;
            self.space();
            let value = match self.peek() {
                Some('$') => Value::Variable(self.variable()?),
                _ => match self.literal()? {
                    Some(value) => Value::Literal(value),
                    None => return Err(self.refused("the value of the option")),
                },
            };
            options.push(NamedOption { name, value, at });
        }
    }

    /// `*(s attribute) o`, where `separated` says what the space already read was.
    fn attributes(&mut self, mut separated: Space) -> Result<Vec<Attribute>, Refused> {
        let mut attributes = Vec::new();
        while separated == Space::Some && self.take("@") {
            let name = self.identifier("the name of the attribute")?;
            separated = self.space();
            let value = if self.take("=") {
                self.space();
                let Some(value) = self.literal()? else {
                    return Err(self.refused("the value of the attribute, a literal,"));
                };
                separated = self.space();
                Some(value)
            } else {
                None
            };
            attributes.push(Attribute { name, value });
        }
        Ok(attributes)
    }

    /// `variable = "$" name`.
    fn variable(&mut self) -> Result<Variable, Refused> {
        let at = self.at;
        self.expect("$", "a variable, its $ first,")?;
        let name = self.name("the name of the variable")?;
        Ok(Variable { name, at })
    }

    /// `identifier = [namespace ":"] name`.
    fn identifier(&mut self, expected: &'static str) -> Result<Identifier, Refused> {
        let first = self.name(expected)?;
        if !self.take(":") {
            return Ok(Identifier {
                namespace: None,
                name: first,
            });
        }
        let name = self.name("a name after the namespace")?;
        Ok(Identifier {
            namespace: Some(first),
            name,
        })
    }

    /// `name = [bidi] name-start *name-char [bidi]`, without its marks of direction.
    fn name(&mut self, expected: &'static str) -> Result<String, Refused> {
        self.direction_mark();
        if !self.peek().is_some_and(is_name_start) {
            return Err(self.refused(expected));
        }
        let name = nfc(self.run(is_name_char));
        self.direction_mark();
        Ok(name)
    }

    /// `[bidi]`.
    fn direction_mark(&mut self) {
        if let Some(c) = self.peek().filter(|&c| is_direction_mark(c)) {
            self.at += c.len_utf8();
        }
    }

    /// `literal = quoted-literal / unquoted-literal`, or `None` where none begins here.
    fn literal(&mut self) -> Result<Option<String>, Refused> {
        if !self.take("|") {
            let unquoted = self.run(is_name_char);
            return Ok((!unquoted.is_empty()).then(|| unquoted.to_string()));
        }
        let mut value = String::new();
        loop {
            let read = self.run(|c| !matches!(c, '\0' | '\\' | '|'));
            value.push_str(read);
            match self.peek() {
                Some('\\') => value.push(self.escaped()?),
                Some('|') => {
                    self.take("|");
                    return Ok(Some(value));
                }
                Some(_) => return Err(self.refused("a character other than U+0000")),
                None => return Err(self.refused("the | that ends the literal")),
            }
        }
    }
}

// ── The data model ──────────────────────────────────────────────

/// Every data model error of `message`, by the rule it breaks.
fn data_model_errors(message: &Message) -> Vec<Refused> {
    let mut refused = Vec::new();
    duplicate_declarations(&message.declarations, &mut refused);
    duplicate_option_names(message, &mut refused);
    if let Body::Select(select) = &message.body {
        choice_errors(&message.declarations, select, &mut refused);
    }
    refused
}

/// The variables `function` gives its options.
fn variables_of(function: Option<&Function>) -> impl Iterator<Item = &str> {
    function
        .into_iter()
        .flat_map(|function| &function.options)
        .filter_map(|option| match &option.value {
            Value::Variable(variable) => Some(variable.name.as_str()),
            Value::Literal(_) => None,
        })
}

/// Duplicate Declaration: a declaration of a variable a declaration before it declares or
/// reads, or that its own value reads. What an `.input` reads of itself is the argument it
/// declares.
fn duplicate_declarations(declarations: &[Declaration], refused: &mut Vec<Refused>) {
    let mut met: Vec<&str> = Vec::new();
    for declaration in declarations {
        let declared = declaration.variable();
        if let Declaration::Local {
            value:
                Expression {
                    operand: Some(Value::Variable(operand)),
                    ..
                },
            ..
        } = declaration
        {
            met.push(&operand.name);
        }
        met.extend(variables_of(declaration.function()));
        if met.contains(&declared.name.as_str()) {
            refused.push(Refused {
                at: declared.at,
                error: MessageError::DuplicateDeclaration {
                    variable: declared.name.clone(),
                },
            });
        }
        met.push(&declared.name);
    }
}

/// Duplicate Option Name, of each function and each markup of `message`.
fn duplicate_option_names(message: &Message, refused: &mut Vec<Refused>) {
    let patterns: Vec<&Pattern> = match &message.body {
        Body::Pattern(pattern) => vec![pattern],
        Body::Select(select) => select.variants.iter().map(|v| &v.pattern).collect(),
    };
    let declared = message
        .declarations
        .iter()
        .filter_map(Declaration::function);
    let placed = patterns
        .into_iter()
        .flatten()
        .filter_map(|part| match part {
            Part::Text(_) => None,
            Part::Expression(expression) => expression.function.as_ref().map(|f| &f.options),
            Part::Markup(markup) => Some(&markup.options),
        });
    for options in declared.map(|f| &f.options).chain(placed) {
        for (index, option) in options.iter().enumerate() {
            if options[..index].iter().any(|met| met.name == option.name) {
                refused.push(Refused {
                    at: option.at,
                    error: MessageError::DuplicateOptionName {
                        option: option.name.to_string(),
                    },
                });
            }
        }
    }
}

/// Whether `variable`, declared among `declarations`, is given a function by its declaration
/// or by that of the variable its value is, one declaration before another.
fn has_function(mut declarations: &[Declaration], variable: &str) -> bool {
    let mut variable = variable;
    while let Some(index) = declarations
        .iter()
        .rposition(|declaration| declaration.variable().name == variable)
    {
        let declaration = &declarations[index];
        if declaration.function().is_some() {
            return true;
        }
        let Declaration::Local {
            value:
                Expression {
                    operand: Some(Value::Variable(operand)),
                    ..
                },
            ..
        } = declaration
        else {
            return false;
        };
        variable = &operand.name;
        declarations = &declarations[..index];
    }
    false
}

/// The errors of a choice: Missing Selector Annotation, Variant Key Mismatch, Duplicate
/// Variant and Missing Fallback Variant.
fn choice_errors(declarations: &[Declaration], select: &Select, refused: &mut Vec<Refused>) {
    for selector in &select.selectors {
        if !has_function(declarations, &selector.name) {
            refused.push(Refused {
                at: selector.at,
                error: MessageError::MissingSelectorAnnotation {
                    selector: selector.name.clone(),
                },
            });
        }
    }
    for (index, variant) in select.variants.iter().enumerate() {
        if variant.keys.len() != select.selectors.len() {
            refused.push(Refused {
                at: variant.at,
                error: MessageError::VariantKeyMismatch {
                    keys: variant.keys.len(),
                    selectors: select.selectors.len(),
                },
            });
        }
        if select.variants[..index]
            .iter()
            .any(|met| met.keys == variant.keys)
        {
            let keys: Vec<String> = variant.keys.iter().map(Key::to_string).collect();
            refused.push(Refused {
                at: variant.at,
                error: MessageError::DuplicateVariant {
                    keys: keys.join(" "),
                },
            });
        }
    }
    let falls_back = |variant: &Variant| variant.keys.iter().all(|key| *key == Key::Any);
    if !select.variants.iter().any(falls_back) {
        refused.push(Refused {
            at: select.selectors[0].at,
            error: MessageError::MissingFallbackVariant,
        });
    }
}
