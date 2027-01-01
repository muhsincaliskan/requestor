use super::cursor::Cursor;
use super::{EnumDeclaration, FieldDeclaration, MessageDeclaration, TypeDeclaration};
use crate::protobuf::error::SyntaxProblem;

const SINGULAR_LABELS: [&str; 2] = ["optional", "required"];
const REPEATED_LABEL: &str = "repeated";
const GROUP: &str = "group";
const MAP: &str = "map";
const JSON_NAME_OPTION: &str = "json_name";
const PACKED_OPTION: &str = "packed";
const TRUE: &str = "true";
const CLOSING_BRACE: &str = "\"}\"";

struct FieldTail {
    number: u32,
    json_name: Option<String>,
    packed: Option<bool>,
}

impl MessageDeclaration {
    pub(super) fn pack_lists_unless_declared(&mut self, packed: bool) {
        for field in &mut self.fields {
            field.packed.get_or_insert(packed);
        }
        for message in &mut self.messages {
            message.pack_lists_unless_declared(packed);
        }
    }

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
        let name = cursor.word()?;
        let first = self.fields.len();
        cursor.open_block()?;
        while !cursor.closes_block() {
            match cursor.peek_word() {
                Some("option") => cursor.skip_statement()?,
                _ => self.field(cursor)?,
            }
        }
        for field in &mut self.fields[first..] {
            field.one_of = Some(name.clone());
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
        let tail = FieldTail::parse(cursor)?;
        cursor.expect(';')?;
        self.fields.push(FieldDeclaration {
            name,
            json_name: tail.json_name,
            number: tail.number,
            repeated,
            packed: tail.packed,
            one_of: None,
            field_type,
        });
        Ok(())
    }

    fn group(&mut self, repeated: bool, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        let name = cursor.word()?;
        let tail = FieldTail::parse(cursor)?;
        self.fields.push(FieldDeclaration {
            name: name.to_lowercase(),
            json_name: tail.json_name,
            number: tail.number,
            repeated,
            packed: tail.packed,
            one_of: None,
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

impl FieldTail {
    fn parse(cursor: &mut Cursor) -> Result<Self, SyntaxProblem> {
        cursor.expect('=')?;
        let mut tail = FieldTail {
            number: cursor.integer()?,
            json_name: None,
            packed: None,
        };
        if cursor.accept('[') {
            while !cursor.accept(']') {
                tail.option(cursor)?;
                cursor.accept(',');
            }
        }
        Ok(tail)
    }

    fn option(&mut self, cursor: &mut Cursor) -> Result<(), SyntaxProblem> {
        if cursor.accept_word(JSON_NAME_OPTION) {
            cursor.expect('=')?;
            self.json_name = Some(cursor.text()?);
        } else if cursor.accept_word(PACKED_OPTION) {
            cursor.expect('=')?;
            self.packed = Some(cursor.word()? == TRUE);
        } else {
            cursor.skip_option()?;
        }
        Ok(())
    }
}
