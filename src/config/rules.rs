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

    fn value(self, context: &RuleContext) -> Option<&str> {
        match self {
            Self::User => context.user.as_deref(),
            Self::Host => context.host.as_deref(),
            Self::Dir => context.dir.as_deref(),
            Self::Command => context.command.as_deref(),
        }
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
    /// `!=` and `!~` included.
    pub fn evaluate(&self, context: &RuleContext) -> bool {
        match self {
            Self::Or(left, right) => left.evaluate(context) || right.evaluate(context),
            Self::And(left, right) => left.evaluate(context) && right.evaluate(context),
            Self::Not(inner) => !inner.evaluate(context),
            Self::Test {
                field,
                negated,
                pattern,
            } => field.value(context).is_some_and(|value| {
                let separator = (*field == Field::Dir).then_some('/');
                pattern.matches(value, context.home.as_deref(), separator) != *negated
            }),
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
mod tests {
    use super::*;

    fn context() -> RuleContext {
        RuleContext {
            user: Some("me".into()),
            host: None,
            dir: Some("/home/me/slides/2026/intro".into()),
            home: Some("/home/me".into()),
            command: Some("vim".into()),
        }
    }

    fn holds(when: &str) -> bool {
        Expr::parse(when).unwrap().evaluate(&context())
    }

    fn error(when: &str) -> (usize, RuleError) {
        let error = Expr::parse(when).unwrap_err();
        (error.column, error.reason)
    }

    #[test]
    fn equality_is_exact() {
        assert!(holds(r#"user == "me""#));
        assert!(!holds(r#"user == "m""#));
        assert!(!holds(r#"user == "m*""#));
        assert!(holds(r#"user != "root""#));
    }

    #[test]
    fn and_binds_tighter_than_or_and_not_than_and() {
        assert!(holds(r#"user == "me" || user == "x" && command == "x""#));
        assert!(!holds(r#"(user == "me" || user == "x") && command == "x""#));
        assert!(holds(r#"!(user == "x") && command == "vim""#));
        assert!(!holds(r#"!(user == "me" && command == "vim")"#));
        assert!(holds(r#"!!user=="me""#));
    }

    #[test]
    fn globs_match_the_whole_value() {
        assert!(holds(r#"command ~ "v*""#));
        assert!(holds(r#"command ~ "v?m""#));
        assert!(!holds(r#"command ~ "v?""#));
        assert!(holds(r#"command !~ "em*""#));
    }

    #[test]
    fn a_star_stays_in_one_directory_and_two_do_not() {
        assert!(!holds(r#"dir ~ "~/slides/*""#));
        assert!(holds(r#"dir ~ "~/slides/*/*""#));
        assert!(holds(r#"dir ~ "~/slides/**""#));
        assert!(holds(r#"dir ~ "~/slides/2026/intro/**""#));
        assert!(holds(r#"dir ~ "/home/**/intro""#));
        assert!(holds(r#"dir ~ "~/**/slides/2026/intro""#));
        assert!(holds(r#"dir ~ "**""#));
        assert!(!holds(r#"dir ~ "~/slide/**""#));
    }

    #[test]
    fn the_tilde_is_the_home_of_the_context() {
        assert!(holds(r#"dir == "~/slides/2026/intro""#));
        let mut other = context();
        other.home = None;
        assert!(!Expr::parse(r#"dir ~ "~/**""#).unwrap().evaluate(&other));
    }

    #[test]
    fn a_missing_value_matches_nothing() {
        assert!(!holds(r#"host == "prod""#));
        assert!(!holds(r#"host != "prod""#));
        assert!(!holds(r#"host ~ "*""#));
        assert!(holds(r#"!(host == "prod")"#));
    }

    #[test]
    fn strings_keep_escaped_quotes_and_backslashes() {
        let mut context = context();
        context.command = Some(r#"a"b\c\d"#.into());
        let expr = Expr::parse(r#"command == "a\"b\\c\d""#).unwrap();
        assert!(expr.evaluate(&context));
    }

    #[test]
    fn errors_tell_their_column() {
        assert_eq!(error(""), (1, RuleError::ExpectedCondition));
        assert_eq!(
            error(r#"uid == "0""#),
            (1, RuleError::UnknownField("uid".into()))
        );
        assert_eq!(error("user = \"a\""), (6, RuleError::ExpectedOperator));
        assert_eq!(error("user == a"), (9, RuleError::ExpectedString));
        assert_eq!(error("user == \"a"), (9, RuleError::UnterminatedString));
        assert_eq!(
            error("(user == \"a\""),
            (13, RuleError::ExpectedParenthesis)
        );
        assert_eq!(error("user == \"a\" x"), (13, RuleError::Unexpected('x')));
        assert_eq!(
            error("user == \"a\" &&"),
            (15, RuleError::ExpectedCondition)
        );
        let deep = "!".repeat(MAX_DEPTH + 1);
        assert_eq!(error(&deep).1, RuleError::TooDeep);
    }

    #[test]
    fn matching_rules_keep_the_order_of_the_file() {
        let rules = [
            Rule::new("a".into(), r#"command == "vim""#.into()),
            Rule::new("b".into(), r#"command == "x""#.into()),
            Rule::new("broken".into(), "command ==".into()),
            Rule::new(String::new(), r#"command == "vim""#.into()),
            Rule::new("c".into(), r#"user == "me""#.into()),
        ];
        assert_eq!(matching_profiles(&rules, &context()), ["a", "c"]);
    }
}
