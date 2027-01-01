mod cursor;
mod lexer;
mod message;
mod service;

use super::error::SyntaxProblem;
use cursor::Cursor;

pub use service::{MessageReference, ServiceDeclaration};

const DEFINITION: &str = "a message, enum, service or import";
const IMPORT_MODIFIERS: [&str; 3] = ["public", "weak", "option"];
const UNPACKED_SYNTAX: &str = "proto2";
const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Debug, Default)]
pub struct FileDeclaration {
    pub package: String,
    pub imports: Vec<String>,
    pub messages: Vec<MessageDeclaration>,
    pub enums: Vec<EnumDeclaration>,
    pub services: Vec<ServiceDeclaration>,
    packs_lists: bool,
}

#[derive(Debug, Default)]
pub struct MessageDeclaration {
    pub name: String,
    pub fields: Vec<FieldDeclaration>,
    pub messages: Vec<MessageDeclaration>,
    pub enums: Vec<EnumDeclaration>,
}

#[derive(Debug)]
pub struct FieldDeclaration {
    pub name: String,
    pub json_name: Option<String>,
    pub number: u32,
    pub repeated: bool,
    pub packed: Option<bool>,
    pub one_of: Option<String>,
    pub field_type: TypeDeclaration,
}

#[derive(Debug)]
pub enum TypeDeclaration {
    Named(String),
    Group(String),
    Map { key: String, value: String },
}

#[derive(Debug)]
pub struct EnumDeclaration {
    pub name: String,
    pub values: Vec<(String, i32)>,
}

impl FileDeclaration {
    pub fn parse(text: &str) -> Result<Self, SyntaxProblem> {
        let mut cursor = Cursor::over(text.trim_start_matches(BYTE_ORDER_MARK))?;
        let mut file = FileDeclaration::default();
        while !cursor.reaches_end() {
            file.definition(&mut cursor)?;
        }
        for message in &mut file.messages {
            message.pack_lists_unless_declared(file.packs_lists);
        }
        Ok(file)
    }

    fn definition(&mut self, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        cursor.skip_visibility();
        match cursor.peek_word() {
            Some("message") => self.messages.push(MessageDeclaration::parse(cursor)?),
            Some("enum") => self.enums.push(EnumDeclaration::parse(cursor)?),
            Some("import") => self.imports.push(import(cursor)?),
            Some("package") => {
                cursor.word()?;
                self.package = cursor.full_name()?;
                cursor.expect(';')?;
            }
            Some("syntax" | "edition") => {
                cursor.word()?;
                cursor.expect('=')?;
                self.packs_lists = cursor.text()? != UNPACKED_SYNTAX;
                cursor.expect(';')?;
            }
            Some("option") => cursor.skip_statement()?,
            Some("service") => self.services.push(ServiceDeclaration::parse(cursor)?),
            Some("extend") => cursor.skip_block()?,
            _ => return Err(cursor.problem(DEFINITION)),
        }
        Ok(())
    }
}

impl EnumDeclaration {
    fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.word()?;
        let name = cursor.word()?;
        let mut values = Vec::new();
        cursor.open_block()?;
        while !cursor.closes_block() {
            match cursor.peek_word() {
                Some("option" | "reserved") if !cursor.is_followed_by('=') => {
                    cursor.skip_statement()?;
                }
                None => return Err(cursor.problem("\"}\"")),
                Some(_) => {
                    let value = cursor.word()?;
                    cursor.expect('=')?;
                    values.push((value, cursor.integer()?));
                    cursor.skip_statement()?;
                }
            }
        }
        Ok(EnumDeclaration { name, values })
    }
}

fn import(cursor: &mut Cursor) -> Result<String, SyntaxProblem> {
    cursor.word()?;
    for modifier in IMPORT_MODIFIERS {
        cursor.accept_word(modifier);
    }
    let path = cursor.text()?;
    cursor.expect(';')?;
    Ok(path)
}
