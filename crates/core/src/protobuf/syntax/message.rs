use super::cursor::Cursor;
use super::{EnumDeclaration, FieldDeclaration, MessageDeclaration, TypeDeclaration};
use crate::protobuf::error::SyntaxProblem;

const SINGULAR_LABELS: [&str; 2] = ["optional", "required"];
const REPEATED_LABEL: &str = "repeated";
const GROUP: &str = "group";
const MAP: &str = "map";
const JSON_NAME_OPTION: &str = "json_name";
const CLOSING_BRACE: &str = "\"}\"";

impl MessageDeclaration {
    pub(super) fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.word()?;
        let name = cursor.word()?;
        MessageDeclaration::named(name, cursor)
    }

    fn named(name: String, cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        let mut message = MessageDeclaration {
            name,
            ..MessageDeclaration::default()
        };
        cursor.open_block()?;
        while !cursor.closes_block() {
            message.member(cursor)?;
        }
        Ok(message)
    }

    fn member(&mut self, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        cursor.skip_visibility();
        match cursor.peek_word() {
            Some("message") => self.messages.push(MessageDeclaration::parse(cursor)?),
            Some("enum") => self.enums.push(EnumDeclaration::parse(cursor)?),
            Some("oneof") => self.one_of(cursor)?,
            Some("extend") => cursor.skip_block()?,
            Some("option" | "reserved" | "extensions") => cursor.skip_statement()?,
            _ if cursor.is_finished() => return Err(cursor.problem(CLOSING_BRACE)),
            _ => self.field(cursor)?,
        }
        Ok(())
    }

    fn one_of(&mut self, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        cursor.word()?;
        cursor.word()?;
        cursor.open_block()?;
        while !cursor.closes_block() {
            match cursor.peek_word() {
                Some("option") => cursor.skip_statement()?,
                _ => self.field(cursor)?,
            }
        }
        Ok(())
    }

    fn field(&mut self, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        for label in SINGULAR_LABELS {
            cursor.accept_word(label);
        }
        let repeated = cursor.accept_word(REPEATED_LABEL);
        if cursor.accept_word(GROUP) {
            return self.group(repeated, cursor);
        }
        let field_type = TypeDeclaration::parse(cursor)?;
        let name = cursor.word()?;
        let (number, json_name) = numbered(cursor)?;
        cursor.expect(';')?;
        self.fields.push(FieldDeclaration {
            name,
            json_name,
            number,
            repeated,
            field_type,
        });
        Ok(())
    }

    fn group(&mut self, repeated: bool, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        let name = cursor.word()?;
        let (number, json_name) = numbered(cursor)?;
        self.fields.push(FieldDeclaration {
            name: name.to_lowercase(),
            json_name,
            number,
            repeated,
            field_type: TypeDeclaration::Group(name.clone()),
        });
        self.messages.push(MessageDeclaration::named(name, cursor)?);
        Ok(())
    }
}

impl TypeDeclaration {
    fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        if !(cursor.peek_word() == Some(MAP) && cursor.is_followed_by('<')) {
            return cursor.full_name().map(TypeDeclaration::Named);
        }
        cursor.word()?;
        cursor.expect('<')?;
        let key = cursor.full_name()?;
        cursor.expect(',')?;
        let value = cursor.full_name()?;
        cursor.expect('>')?;
        Ok(TypeDeclaration::Map { key, value })
    }
}

fn numbered(cursor: &mut Cursor) -> Result<(u32, Option<String>), SyntaxProblem> {
    cursor.expect('=')?;
    let number = cursor.integer()?;
    let mut json_name = None;
    if cursor.accept('[') {
        while !cursor.accept(']') {
            if cursor.accept_word(JSON_NAME_OPTION) {
                cursor.expect('=')?;
                json_name = Some(cursor.text()?);
            } else {
                cursor.skip_option()?;
            }
            cursor.accept(',');
        }
    }
    Ok((number, json_name))
}
