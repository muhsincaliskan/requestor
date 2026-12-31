use std::fmt;

use crate::protobuf::error::SyntaxProblem;

const LINE_COMMENT: &str = "//";
const BLOCK_COMMENT_START: &str = "/*";
const BLOCK_COMMENT_END: &str = "*/";
const ESCAPE: char = '\\';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(String),
    Number(String),
    Text(String),
    Symbol(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lexeme {
    pub token: Token,
    pub line: usize,
}

struct Lexer<'a> {
    rest: &'a str,
    line: usize,
}

impl fmt::Display for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Word(text) | Token::Number(text) | Token::Text(text) => {
                write!(formatter, "\"{text}\"")
            }
            Token::Symbol(symbol) => write!(formatter, "\"{symbol}\""),
        }
    }
}

impl Lexeme {
    pub fn read_all(text: &str) -> Result<Vec<Lexeme>, SyntaxProblem> {
        let mut lexer = Lexer {
            rest: text,
            line: 1,
        };
        let mut lexemes = Vec::new();
        while let Some(lexeme) = lexer.next()? {
            lexemes.push(lexeme);
        }
        Ok(lexemes)
    }
}

impl Lexer<'_> {
    fn next(&mut self) -> Result<Option<Lexeme>, SyntaxProblem> {
        self.skip_blank()?;
        let line = self.line;
        let Some(first) = self.rest.chars().next() else {
            return Ok(None);
        };
        let token = match first {
            '"' | '\'' => Token::Text(self.quoted(first)?),
            digit if digit.is_ascii_digit() => {
                Token::Number(self.take_while(|character| is_word(character) || character == '.'))
            }
            start if is_word(start) => Token::Word(self.take_while(is_word)),
            symbol => {
                self.advance(symbol.len_utf8());
                Token::Symbol(symbol)
            }
        };
        Ok(Some(Lexeme { token, line }))
    }

    fn skip_blank(&mut self) -> Result<(), SyntaxProblem> {
        loop {
            let blank = self.rest.len() - self.rest.trim_start().len();
            self.advance(blank);
            if self.rest.starts_with(LINE_COMMENT) {
                self.advance(self.rest.find('\n').unwrap_or(self.rest.len()));
            } else if self.rest.starts_with(BLOCK_COMMENT_START) {
                let end = self
                    .rest
                    .find(BLOCK_COMMENT_END)
                    .ok_or_else(|| self.unclosed(BLOCK_COMMENT_END))?;
                self.advance(end + BLOCK_COMMENT_END.len());
            } else {
                return Ok(());
            }
        }
    }

    fn quoted(&mut self, quote: char) -> Result<String, SyntaxProblem> {
        let mut escaped = false;
        let end = self.rest[quote.len_utf8()..].find(|character| {
            let closes = character == quote && !escaped;
            escaped = character == ESCAPE && !escaped;
            closes
        });
        let end = end.ok_or_else(|| self.unclosed(&quote.to_string()))?;
        let start = quote.len_utf8();
        let text = self.rest[start..start + end].to_string();
        self.advance(start + end + quote.len_utf8());
        Ok(text)
    }

    fn take_while(&mut self, belongs: impl Fn(char) -> bool) -> String {
        let end = self
            .rest
            .find(|character| !belongs(character))
            .unwrap_or(self.rest.len());
        let taken = self.rest[..end].to_string();
        self.advance(end);
        taken
    }

    fn advance(&mut self, bytes: usize) {
        let (passed, rest) = self.rest.split_at(bytes);
        self.line += passed.matches('\n').count();
        self.rest = rest;
    }

    fn unclosed(&self, closing: &str) -> SyntaxProblem {
        SyntaxProblem::at_end(self.line, format!("a closing {closing}"))
    }
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}
