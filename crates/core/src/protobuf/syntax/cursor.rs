use super::lexer::{Lexeme, Token};
use crate::protobuf::error::SyntaxProblem;

const END_OF_FILE: &str = "the end of the file";
const MAX_NESTING: usize = 64;
const VISIBILITY_KEYWORDS: [&str; 2] = ["export", "local"];
const DEFINITION_KEYWORDS: [&str; 2] = ["message", "enum"];
const NAME: &str = "a name";
const NUMBER: &str = "a number";
const TEXT: &str = "quoted text";
const HEX_PREFIXES: [&str; 2] = ["0x", "0X"];
const HEX_RADIX: u32 = 16;
const OCTAL_PREFIX: &str = "0";
const OCTAL_RADIX: u32 = 8;
const DECIMAL_RADIX: u32 = 10;
const NAME_SEPARATOR: char = '.';

pub struct Cursor {
    lexemes: Vec<Lexeme>,
    position: usize,
    depth: usize,
}

impl SyntaxProblem {
    pub fn at_end(line: usize, expected: impl Into<String>) -> Self {
        SyntaxProblem {
            line,
            expected: expected.into(),
            found: END_OF_FILE.to_string(),
        }
    }
}

impl Cursor {
    pub fn over(text: &str) -> Result<Self, SyntaxProblem> {
        Ok(Cursor {
            lexemes: Lexeme::read_all(text)?,
            position: 0,
            depth: 0,
        })
    }

    pub fn is_finished(&self) -> bool {
        self.position >= self.lexemes.len()
    }

    pub fn peek(&self) -> Option<&Token> {
        self.lexemes.get(self.position).map(|lexeme| &lexeme.token)
    }

    pub fn peek_word(&self) -> Option<&str> {
        match self.peek() {
            Some(Token::Word(word)) => Some(word),
            _ => None,
        }
    }

    pub fn is_followed_by(&self, symbol: char) -> bool {
        self.lexemes
            .get(self.position + 1)
            .is_some_and(|lexeme| lexeme.token == Token::Symbol(symbol))
    }

    pub fn accept(&mut self, symbol: char) -> bool {
        let found = self.peek() == Some(&Token::Symbol(symbol));
        self.position += usize::from(found);
        found
    }

    pub fn open_block(&mut self) -> Result<(), SyntaxProblem> {
        if self.depth >= MAX_NESTING {
            return Err(self.problem(format!("at most {MAX_NESTING} nested messages")));
        }
        self.expect('{')?;
        self.depth += 1;
        Ok(())
    }

    pub fn skip_visibility(&mut self) {
        let is_visibility = self
            .peek_word()
            .is_some_and(|word| VISIBILITY_KEYWORDS.contains(&word));
        let next = self.lexemes.get(self.position + 1);
        let defines = next.is_some_and(|lexeme| match &lexeme.token {
            Token::Word(word) => DEFINITION_KEYWORDS.contains(&word.as_str()),
            _ => false,
        });
        self.position += usize::from(is_visibility && defines);
    }

    pub fn closes_block(&mut self) -> bool {
        self.skip_empty_statements();
        let closes = self.accept('}');
        self.depth -= usize::from(closes);
        closes
    }

    pub fn reaches_end(&mut self) -> bool {
        self.skip_empty_statements();
        self.is_finished()
    }

    fn skip_empty_statements(&mut self) {
        while self.accept(';') {}
    }

    pub fn accept_word(&mut self, word: &str) -> bool {
        let found = self.peek_word() == Some(word);
        self.position += usize::from(found);
        found
    }

    pub fn expect(&mut self, symbol: char) -> Result<(), SyntaxProblem> {
        if self.accept(symbol) {
            return Ok(());
        }
        Err(self.problem(Token::Symbol(symbol).to_string()))
    }

    pub fn word(&mut self) -> Result<String, SyntaxProblem> {
        match self.peek() {
            Some(Token::Word(word)) => {
                let word = word.clone();
                self.position += 1;
                Ok(word)
            }
            _ => Err(self.problem(NAME)),
        }
    }

    pub fn full_name(&mut self) -> Result<String, SyntaxProblem> {
        let mut name = String::new();
        if self.accept(NAME_SEPARATOR) {
            name.push(NAME_SEPARATOR);
        }
        name.push_str(&self.word()?);
        while self.accept(NAME_SEPARATOR) {
            name.push(NAME_SEPARATOR);
            name.push_str(&self.word()?);
        }
        Ok(name)
    }

    pub fn text(&mut self) -> Result<String, SyntaxProblem> {
        let mut whole: Option<String> = None;
        while let Some(Token::Text(part)) = self.peek() {
            whole = Some(whole.unwrap_or_default() + part);
            self.position += 1;
        }
        whole.ok_or_else(|| self.problem(TEXT))
    }

    pub fn integer<T: TryFrom<i64>>(&mut self) -> Result<T, SyntaxProblem> {
        let start = self.position;
        let sign = if self.accept('-') { -1 } else { 1 };
        let value = match self.peek() {
            Some(Token::Number(digits)) => parsed_integer(digits),
            _ => None,
        };
        let value = value.and_then(|value| T::try_from(sign * value).ok());
        if value.is_none() {
            self.position = start;
        }
        let value = value.ok_or_else(|| self.problem(NUMBER))?;
        self.position += 1;
        Ok(value)
    }

    pub fn skip_statement(&mut self) -> Result<(), SyntaxProblem> {
        while !self.accept(';') {
            self.skip_one(';')?;
        }
        Ok(())
    }

    pub fn skip_option(&mut self) -> Result<(), SyntaxProblem> {
        while !matches!(self.peek(), Some(Token::Symbol(',' | ']'))) {
            self.skip_one(']')?;
        }
        Ok(())
    }

    pub fn skip_block(&mut self) -> Result<(), SyntaxProblem> {
        while self.peek() != Some(&Token::Symbol('{')) {
            self.skip_one('{')?;
        }
        self.skip_one('}')
    }

    fn skip_one(&mut self, awaited: char) -> Result<(), SyntaxProblem> {
        let mut depth = 0_usize;
        loop {
            match self.peek() {
                None => return Err(self.problem(Token::Symbol(awaited).to_string())),
                Some(Token::Symbol('{' | '[' | '(')) => depth += 1,
                Some(Token::Symbol('}' | ']' | ')')) => depth = depth.saturating_sub(1),
                Some(_) => {}
            }
            self.position += 1;
            if depth == 0 {
                return Ok(());
            }
        }
    }

    pub fn problem(&self, expected: impl Into<String>) -> SyntaxProblem {
        match self.lexemes.get(self.position) {
            Some(lexeme) => SyntaxProblem {
                line: lexeme.line,
                expected: expected.into(),
                found: lexeme.token.to_string(),
            },
            None => {
                let line = self.lexemes.last().map_or(1, |lexeme| lexeme.line);
                SyntaxProblem::at_end(line, expected)
            }
        }
    }
}

fn parsed_integer(digits: &str) -> Option<i64> {
    let hex = HEX_PREFIXES
        .iter()
        .find_map(|prefix| digits.strip_prefix(prefix));
    let (digits, radix) = match (hex, digits.strip_prefix(OCTAL_PREFIX)) {
        (Some(hex), _) => (hex, HEX_RADIX),
        (None, Some(octal)) if !octal.is_empty() => (octal, OCTAL_RADIX),
        _ => (digits, DECIMAL_RADIX),
    };
    i64::from_str_radix(digits, radix).ok()
}
