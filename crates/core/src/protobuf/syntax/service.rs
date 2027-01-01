use super::cursor::Cursor;
use crate::protobuf::error::SyntaxProblem;

const STREAM: &str = "stream";
const METHOD: &str = "an rpc method";

#[derive(Debug)]
pub struct ServiceDeclaration {
    pub name: String,
    pub methods: Vec<MethodDeclaration>,
}

#[derive(Debug)]
pub struct MethodDeclaration {
    pub name: String,
    pub input: MessageReference,
    pub output: MessageReference,
}

#[derive(Debug)]
pub struct MessageReference {
    pub name: String,
    pub streamed: bool,
}

impl ServiceDeclaration {
    pub(super) fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.word()?;
        let name = cursor.word()?;
        let mut methods = Vec::new();
        cursor.open_block()?;
        while !cursor.closes_block() {
            match cursor.peek_word() {
                Some("option") => cursor.skip_statement()?,
                Some("rpc") => methods.push(MethodDeclaration::parse(cursor)?),
                _ => return Err(cursor.problem(METHOD)),
            }
        }
        Ok(ServiceDeclaration { name, methods })
    }
}

impl MethodDeclaration {
    fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.word()?;
        let name = cursor.word()?;
        let input = MessageReference::parse(cursor)?;
        cursor.word()?;
        let output = MessageReference::parse(cursor)?;
        if !cursor.accept(';') {
            cursor.skip_block()?;
        }
        Ok(MethodDeclaration {
            name,
            input,
            output,
        })
    }
}

impl MessageReference {
    fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.expect('(')?;
        let streamed = cursor.accept_word(STREAM);
        let name = cursor.full_name()?;
        cursor.expect(')')?;
        Ok(MessageReference { name, streamed })
    }
}
