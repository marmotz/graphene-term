//! Rules switching the appearance of a pane: `[[profiles.rules]]`, each naming a profile
//! and the condition (`when`) on what runs in the pane.
//!
//! ```text
//! expr    := or
//! or      := and ( "||" and )*
//! and     := unary ( "&&" unary )*
//! unary   := "!" unary | "(" expr ")" | test
//! test    := field ( "==" | "!=" | "~" | "!~" ) string
//! field   := "user" | "host" | "dir" | "command"
//! string  := '"' ... '"'   (escapes \" and \\)
//! ```

use crate::i18n::RuleError;
use crate::terminal::context::RuleContext;

/// Deepest nesting of parentheses and `!` accepted, so that a file cannot overflow the
/// stack.
const MAX_DEPTH: usize = 64;

/// A rule of `[[profiles.rules]]`; the order of the file is their priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Name of the profile whose appearance applies.
    pub profile: String,
    /// The condition as written.
    pub when: String,
    /// The parsed condition; a rule whose condition does not parse never applies.
    pub expr: Result<Expr, ParseError>,
}

impl Rule {
    pub fn new(profile: String, when: String) -> Self {
        let expr = Expr::parse(&when);
        Self {
            profile,
            when,
            expr,
        }
    }

    pub fn matches(&self, context: &RuleContext) -> bool {
        self.expr.as_ref().is_ok_and(|expr| expr.evaluate(context))
    }
}

/// The profiles of the rules of `rules` that apply in `context`, in the order of the file.
pub fn matching_profiles(rules: &[Rule], context: &RuleContext) -> Vec<String> {
    rules
        .iter()
        .filter(|rule| !rule.profile.is_empty() && rule.matches(context))
        .map(|rule| rule.profile.clone())
        .collect()
}

/// Why a condition does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Position in the condition, in characters, from 1.
    pub column: usize,
    pub reason: RuleError,
}

/// What a test compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    User,
    Host,
    Dir,
    Command,
}

impl Field {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "user" => Some(Self::User),
            "host" => Some(Self::Host),
            "dir" => Some(Self::Dir),
            "command" => Some(Self::Command),
            _ => None,
        }
    }

    /// The values a test of this field compares, none when the context has none. A
    /// host has two: its `HostName` and the name typed for it.
    fn values(self, context: &RuleContext) -> impl Iterator<Item = &str> {
        let (value, other) = match self {
            Self::User => (&context.user, None),
            Self::Host => (&context.host, context.host_alias.as_deref()),
            Self::Dir => (&context.dir, None),
            Self::Command => (&context.command, None),
        };
        value.as_deref().into_iter().chain(other)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    Literal(char),
    /// `?`
    One,
    /// `*`
    Star,
    /// `**`
    Globstar,
}

/// The string of a test, compiled when the configuration is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The string starts at the home directory (`~`), only for `dir`.
    home: bool,
    tokens: Vec<Token>,
}

impl Pattern {
    fn new(field: Field, text: &str, glob: bool) -> Self {
        let tilde = field == Field::Dir && (text == "~" || text.starts_with("~/"));
        let mut chars = text.chars().skip(usize::from(tilde)).peekable();
        let mut tokens = Vec::new();
        while let Some(c) = chars.next() {
            let token = match c {
                '?' if glob => Token::One,
                '*' if glob => {
                    let mut globstar = false;
                    while chars.next_if_eq(&'*').is_some() {
                        globstar = true;
                    }
                    if globstar {
                        Token::Globstar
                    } else {
                        Token::Star
                    }
                }
                c => Token::Literal(c),
            };
            tokens.push(token);
        }
        Self {
            home: tilde,
            tokens,
        }
    }

    /// Whether `text` matches. `separator` is what `*` and `?` stop at.
    fn matches(&self, text: &str, home: Option<&str>, separator: Option<char>) -> bool {
        let text = if self.home {
            let Some(home) = home.map(|home| home.trim_end_matches('/')) else {
                return false;
            };
            let Some(rest) = text.strip_prefix(home) else {
                return false;
            };
            rest
        } else {
            text
        };
        let text: Vec<char> = text.chars().collect();
        glob_matches(&self.tokens, &text, separator)
    }
}

/// Matches from the end: `after[s]` says whether the tokens following the current one
/// match `text[s..]`.
fn glob_matches(tokens: &[Token], text: &[char], separator: Option<char>) -> bool {
    let len = text.len();
    let free = |c: char| Some(c) != separator;
    let mut after = vec![false; len + 1];
    after[len] = true;
    // The same for the tokens two places further.
    let mut next_after = after.clone();
    for (index, &token) in tokens.iter().enumerate().rev() {
        let mut here = vec![false; len + 1];
        for s in (0..=len).rev() {
            here[s] = match token {
                Token::Literal(c) => s < len && text[s] == c && after[s + 1],
                Token::One => s < len && free(text[s]) && after[s + 1],
                Token::Star => after[s] || s < len && free(text[s]) && here[s + 1],
                Token::Globstar => after[s] || s < len && here[s + 1],
            };
        }
        // `a/**/b` also matches `a/b`.
        if token == Token::Globstar && tokens.get(index + 1) == Some(&Token::Literal('/')) {
            let starts = index == 0 || tokens[index - 1] == Token::Literal('/');
            if starts {
                for s in 0..=len {
                    here[s] |= next_after[s];
                }
            }
        }
        // `a/**` also matches `a`.
        if token == Token::Literal('/') && tokens[index + 1..] == [Token::Globstar] {
            here[len] = true;
        }
        next_after = std::mem::replace(&mut after, here);
    }
    after[0]
}

/// A parsed condition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Test {
        field: Field,
        /// `!=` or `!~`.
        negated: bool,
        pattern: Pattern,
    },
}

impl Expr {
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            at: 0,
            depth: 0,
        };
        let expr = parser.or()?;
        parser.skip_spaces();
        match parser.peek() {
            None => Ok(expr),
            Some(c) => Err(parser.error(RuleError::Unexpected(c))),
        }
    }

    /// Whether the condition holds. A test on a value the context does not have is false,
    /// `!=` and `!~` included. A `host` test holds when the `HostName` or the alias
    /// matches, `!=` and `!~` being its negation: neither matches.
    pub fn evaluate(&self, context: &RuleContext) -> bool {
        match self {
            Self::Or(left, right) => left.evaluate(context) || right.evaluate(context),
            Self::And(left, right) => left.evaluate(context) && right.evaluate(context),
            Self::Not(inner) => !inner.evaluate(context),
            Self::Test {
                field,
                negated,
                pattern,
            } => {
                let separator = (*field == Field::Dir).then_some('/');
                let mut values = field.values(context).peekable();
                values.peek().is_some()
                    && values
                        .any(|value| pattern.matches(value, context.home.as_deref(), separator))
                        != *negated
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// Consumes `symbol` when it comes next, spaces skipped.
    fn eat(&mut self, symbol: &str) -> bool {
        self.skip_spaces();
        let length = symbol.chars().count();
        let found = self
            .chars
            .get(self.at..self.at + length)
            .is_some_and(|next| next.iter().copied().eq(symbol.chars()));
        if found {
            self.at += length;
        }
        found
    }

    fn error(&self, reason: RuleError) -> ParseError {
        ParseError {
            column: self.at + 1,
            reason,
        }
    }

    fn or(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.and()?;
        while self.eat("||") {
            expr = Expr::Or(Box::new(expr), Box::new(self.and()?));
        }
        Ok(expr)
    }

    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.unary()?;
        while self.eat("&&") {
            expr = Expr::And(Box::new(expr), Box::new(self.unary()?));
        }
        Ok(expr)
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error(RuleError::TooDeep));
        }
        let expr = if self.eat("!") {
            Expr::Not(Box::new(self.unary()?))
        } else if self.eat("(") {
            let inner = self.or()?;
            if !self.eat(")") {
                return Err(self.error(RuleError::ExpectedParenthesis));
            }
            inner
        } else {
            self.test()?
        };
        self.depth -= 1;
        Ok(expr)
    }

    fn test(&mut self) -> Result<Expr, ParseError> {
        self.skip_spaces();
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        if self.at == start {
            return Err(self.error(RuleError::ExpectedCondition));
        }
        let name: String = self.chars[start..self.at].iter().collect();
        let Some(field) = Field::parse(&name) else {
            return Err(ParseError {
                column: start + 1,
                reason: RuleError::UnknownField(name),
            });
        };
        let (negated, glob) = if self.eat("==") {
            (false, false)
        } else if self.eat("!=") {
            (true, false)
        } else if self.eat("~") {
            (false, true)
        } else if self.eat("!~") {
            (true, true)
        } else {
            return Err(self.error(RuleError::ExpectedOperator));
        };
        let text = self.string()?;
        Ok(Expr::Test {
            field,
            negated,
            pattern: Pattern::new(field, &text, glob),
        })
    }

    fn string(&mut self) -> Result<String, ParseError> {
        if !self.eat("\"") {
            return Err(self.error(RuleError::ExpectedString));
        }
        let start = self.at;
        let mut text = String::new();
        while let Some(c) = self.peek() {
            self.at += 1;
            match c {
                '"' => return Ok(text),
                '\\' if matches!(self.peek(), Some('"' | '\\')) => {
                    text.extend(self.peek());
                    self.at += 1;
                }
                c => text.push(c),
            }
        }
        Err(ParseError {
            column: start,
            reason: RuleError::UnterminatedString,
        })
    }
}

#[cfg(test)]
mod tests;
